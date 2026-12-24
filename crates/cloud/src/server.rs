use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Features {
    #[serde(default)]
    pub images: bool,
    #[serde(default)]
    pub gifs: bool,
    #[serde(default)]
    pub streams: bool,
    #[serde(default)]
    pub camera: bool,
    #[serde(default)]
    pub passive: bool,
    #[serde(default)]
    pub layers: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Meta {
    pub app: String,
    pub protocol: u32,
    #[serde(default)]
    pub build: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub claimed: bool,
    #[serde(default)]
    pub features: Features,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Target {
    pub server: Option<String>,
    pub code: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Joined {
    pub server: String,
    pub code: Option<String>,
    pub meta: Meta,
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct Saved {
    #[serde(default)]
    current: Option<String>,
    #[serde(default)]
    known: Vec<String>,
}

static CURRENT: Mutex<Option<Option<String>>> = Mutex::new(None);

fn oldest_protocol() -> u32 {
    1
}

fn newest_protocol() -> u32 {
    1
}

fn path() -> PathBuf {
    crate::data_dir().join("server.json")
}

fn read() -> Saved {
    std::fs::read(path()).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

fn write(saved: &Saved) -> Result<()> {
    let path = path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    Ok(std::fs::write(path, serde_json::to_vec(saved)?)?)
}

fn built_in() -> Option<String> {
    option_env!("SEALSCREEN_API_URL").and_then(normalize)
}

fn overridden() -> Option<String> {
    std::env::var("SEALSCREEN_API_URL").ok().as_deref().and_then(normalize)
}

fn load() -> Option<String> {
    load_from(read())
}

fn load_from(mut saved: Saved) -> Option<String> {
    if let Some(url) = saved.current.as_deref().and_then(normalize) {
        return Some(url);
    }
    let url = built_in()?;
    saved.current = Some(url.clone());
    if !saved.known.contains(&url) {
        saved.known.push(url.clone());
    }
    let _ = write(&saved);
    Some(url)
}

pub fn current() -> Option<String> {
    if let Some(url) = overridden() {
        return Some(url);
    }
    CURRENT.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_with(load).clone()
}

pub fn is_built_in(url: &str) -> bool {
    built_in().as_deref() == Some(url)
}

pub fn known() -> Vec<String> {
    listing().1
}

pub fn listing() -> (Option<String>, Vec<String>) {
    let saved = read();
    let current = overridden().or_else(|| CURRENT.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_with(|| load_from(saved.clone())).clone());
    let mut known: Vec<String> = saved.known.iter().filter_map(|url| normalize(url)).collect();
    if let Some(url) = &current {
        if !known.contains(url) {
            known.insert(0, url.clone());
        }
    }
    (current, known)
}

pub fn select(url: &str) -> Result<String> {
    let url = normalize(url).context("endereço de comunidade inválido")?;
    let mut saved = read();
    saved.current = Some(url.clone());
    if !saved.known.contains(&url) {
        saved.known.push(url.clone());
    }
    write(&saved)?;
    *CURRENT.lock().unwrap_or_else(PoisonError::into_inner) = Some(Some(url.clone()));
    Ok(url)
}

pub fn host(url: &str) -> &str {
    url.trim_start_matches("https://").trim_start_matches("http://")
}

pub fn normalize(input: &str) -> Option<String> {
    let text = input.trim();
    let (plain, rest) = match text.split_once("://") {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("https") => (false, rest),
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("http") => (true, rest),
        Some(_) => return None,
        None => (false, text),
    };
    let host = rest.split(['/', '?', '#']).next()?.to_ascii_lowercase();
    let name = host.split(':').next()?;
    let local = name == "localhost" || name == "127.0.0.1";
    let valid = !name.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | ':'));
    if !valid || !(local || name.contains('.')) {
        return None;
    }
    let scheme = if local && (plain || !text.contains("://")) { "http" } else { "https" };
    Some(format!("{scheme}://{host}"))
}

pub fn parse(input: &str) -> Target {
    let text = input.trim();
    if text.is_empty() || text.contains(char::is_whitespace) {
        return Target { server: None, code: None };
    }
    let address = text.contains("://") || text.contains('.') || text.starts_with("localhost");
    if !address {
        return Target { server: None, code: Some(text.into()) };
    }
    let code = text.split_once("/i/").and_then(|(_, rest)| rest.split(['/', '?', '#']).next()).filter(|code| !code.is_empty());
    Target { server: normalize(text), code: code.map(str::to_string) }
}

pub fn invite_link(server: &str, code: &str) -> String {
    format!("{}/i/{code}", server.trim_end_matches('/'))
}

enum Probe {
    Unreachable,
    Stranger,
    Found(Meta),
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| crate::net::builder().timeout_connect(Duration::from_secs(6)).timeout_read(Duration::from_secs(6)).max_idle_connections_per_host(4).build())
}

fn probe(url: &str) -> Probe {
    let response = match agent().get(&format!("{url}/v1/meta")).call() {
        Ok(response) => response,
        Err(ureq::Error::Status(..)) => return Probe::Stranger,
        Err(_) => return Probe::Unreachable,
    };
    match response.into_json::<Meta>() {
        Ok(meta) if meta.app == "telinha" => Probe::Found(meta),
        _ => Probe::Stranger,
    }
}

fn compatible(meta: &Meta) -> Result<()> {
    if meta.protocol > newest_protocol() {
        bail!("Essa comunidade usa uma versão mais nova do Telinha. Atualize o app para entrar.");
    }
    if meta.protocol < oldest_protocol() {
        bail!("O servidor dessa comunidade está desatualizado. Peça para quem a criou atualizar.");
    }
    Ok(())
}

pub fn check(url: &str) -> Result<Meta> {
    match probe(url) {
        Probe::Unreachable => bail!("Não foi possível falar com essa comunidade. Confira o link e a sua internet."),
        Probe::Stranger => bail!("Esse endereço não é de uma comunidade do Telinha, ou o servidor dela está desatualizado."),
        Probe::Found(meta) => compatible(&meta).map(|()| meta),
    }
}

pub fn features(url: &str) -> Result<Option<Features>> {
    match probe(url) {
        Probe::Found(meta) => compatible(&meta).map(|()| Some(meta.features)),
        _ => Ok(None),
    }
}

pub fn connect(input: &str) -> Result<Joined> {
    let target = parse(input);
    let server = target.server.or_else(|| target.code.as_ref().and_then(|_| current()))
        .context("Cole o link do convite inteiro: ele começa com https://")?;
    let meta = check(&server)?;
    let server = select(&server)?;
    Ok(Joined { server, code: target.code, meta })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn normalizing_twice_changes_nothing(input in prop_oneof![any::<String>(), "(https?://|HTTP://|)(localhost|127.0.0.1|[a-zA-Z0-9.-]{1,20})(:[0-9:]{0,6})?(/[a-z?#]{0,5})?"]) {
            if let Some(once) = normalize(&input) {
                prop_assert_eq!(normalize(&once), Some(once.clone()));
            }
            let _ = parse(&input);
        }

        #[test]
        fn every_invite_link_opens(host in "[a-z0-9]{1,12}(\\.[a-z0-9]{1,8}){1,3}(:[1-9][0-9]{1,3})?", code in "[A-Za-z0-9_-]{1,24}") {
            let server = normalize(&host).unwrap();
            let link = invite_link(&server, &code);
            prop_assert_eq!(parse(&link), Target { server: Some(server.clone()), code: Some(code.clone()) });
            prop_assert_eq!(parse(&format!("  {link}?ref=1 ")), Target { server: Some(server), code: Some(code) });
        }
    }

    #[test]
    fn normalizes_addresses() {
        assert_eq!(normalize(" https://Minha.Workers.dev/i/abc ").as_deref(), Some("https://minha.workers.dev"));
        assert_eq!(normalize("minha.workers.dev").as_deref(), Some("https://minha.workers.dev"));
        assert_eq!(normalize("http://minha.workers.dev").as_deref(), Some("https://minha.workers.dev"));
        assert_eq!(normalize("http://127.0.0.1:8787/").as_deref(), Some("http://127.0.0.1:8787"));
        assert_eq!(normalize("localhost:8787").as_deref(), Some("http://localhost:8787"));
        assert_eq!(normalize("https://localhost:8787").as_deref(), Some("https://localhost:8787"));
        assert!(normalize("ftp://a.b").is_none());
        assert!(normalize("sem-ponto").is_none());
        assert!(normalize("a b.c").is_none());
        assert!(normalize("").is_none());
    }

    #[test]
    fn reads_invites() {
        let link = parse("https://minha.workers.dev/i/AbC_12-x");
        assert_eq!(link.server.as_deref(), Some("https://minha.workers.dev"));
        assert_eq!(link.code.as_deref(), Some("AbC_12-x"));
        assert_eq!(parse("minha.workers.dev/i/AbC?x=1").code.as_deref(), Some("AbC"));
        assert_eq!(parse("minha.workers.dev"), Target { server: Some("https://minha.workers.dev".into()), code: None });
        assert_eq!(parse("AbC_12-x"), Target { server: None, code: Some("AbC_12-x".into()) });
        assert_eq!(parse("duas palavras"), Target { server: None, code: None });
        assert_eq!(invite_link("https://minha.workers.dev/", "AbC"), "https://minha.workers.dev/i/AbC");
    }

    #[test]
    #[ignore]
    fn joins_a_live_server() {
        let Ok(url) = std::env::var("TELINHA_TEST_SERVER") else { return };
        assert!(std::env::var_os("TELINHA_TEST_SESSION").is_some());
        crate::set_data_dir(std::env::temp_dir().join(format!("telinha-server-test-{}", std::process::id())));
        assert!(current().is_none());
        assert!(!crate::Api::configured());
        assert!(check("http://127.0.0.1:9").is_err());
        let joined = connect(&url).unwrap();
        assert_eq!(joined.meta.app, "telinha");
        assert!(features(&joined.server).unwrap().is_some());
        assert!(features("http://127.0.0.1:9").unwrap().is_none());
        assert_eq!(current().as_deref(), Some(joined.server.as_str()));
        assert_eq!(known(), [joined.server.clone()]);
        let mut owner = crate::Api::load();
        assert_eq!(owner.server(), joined.server);
        owner.bootstrap("e2e-token", "dono_e2e", "Dono", "senha-de-teste").unwrap();
        let group = owner.create_group("Grupo E2E").unwrap();
        let link = invite_link(&joined.server, &owner.invite_code(&group.id, 1).unwrap());
        let invited = connect(&link).unwrap();
        let mut guest = crate::Api::load();
        guest.clear_session();
        guest.register(invited.code.as_deref().unwrap(), "convidado_e2e", "Convidado", "senha-de-teste").unwrap();
        assert!(guest.groups().unwrap().groups.iter().any(|g| g.id == group.id));
    }
}
