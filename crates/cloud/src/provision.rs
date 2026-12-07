use crate::server;
use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub struct Bundle<'a> {
    pub build: &'a str,
    pub script: &'a str,
    pub migrations: &'a [(&'a str, &'a str)],
}

#[derive(Clone, Debug, Deserialize)]
pub struct Options {
    pub token: String,
    #[serde(default)]
    pub subdomain: Option<String>,
    #[serde(default)]
    pub storage: bool,
    #[serde(default)]
    pub klipy_key: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub subdomain: Option<String>,
    pub deployed: bool,
    pub storage: bool,
    pub storage_enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Account,
    Subdomain,
    Database,
    Migrations,
    Storage,
    Realtime,
    Worker,
    Online,
}

#[derive(Clone, Debug, Serialize)]
pub struct Deployed {
    pub server: String,
    pub bootstrap_token: String,
    pub claimed: bool,
    pub features: server::Features,
}

#[derive(Debug)]
struct Failure {
    status: u16,
    code: i64,
    message: String,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.status {
            401 | 403 => write!(f, "A Cloudflare recusou o token. Confira se ele foi copiado inteiro e se tem todas as permissões pedidas. ({})", self.message),
            0 => write!(f, "Não foi possível falar com a Cloudflare. Confira a sua internet. ({})", self.message),
            _ => write!(f, "A Cloudflare respondeu com um erro: {} (código {})", self.message, self.code),
        }
    }
}

impl std::error::Error for Failure {}

fn name() -> &'static str {
    "telinha"
}

fn compatibility_date() -> &'static str {
    "2026-08-21"
}

fn random_token() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| anyhow!("sem fonte de números aleatórios: {e}"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

struct Cloudflare {
    token: String,
    agent: ureq::Agent,
}

impl Cloudflare {
    fn new(token: &str) -> Result<Self> {
        let token = token.trim().to_string();
        if token.is_empty() || token.contains(char::is_whitespace) {
            bail!("Cole o token da Cloudflare inteiro, sem espaços.");
        }
        let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(60)).build();
        Ok(Self { token, agent })
    }

    fn request(&self, method: &str, path: &str) -> ureq::Request {
        self.agent.request(method, &format!("https://api.cloudflare.com/client/v4{path}")).set("authorization", &format!("Bearer {}", self.token))
    }

    fn read(outcome: std::result::Result<ureq::Response, ureq::Error>) -> std::result::Result<Value, Failure> {
        let (status, response) = match outcome {
            Ok(response) => (response.status(), response),
            Err(ureq::Error::Status(status, response)) => (status, response),
            Err(error) => return Err(Failure { status: 0, code: 0, message: error.to_string() }),
        };
        let body: Value = response.into_json().unwrap_or(Value::Null);
        if (200..300).contains(&status) && body["success"].as_bool().unwrap_or(true) {
            return Ok(body["result"].clone());
        }
        let first = &body["errors"][0];
        Err(Failure { status, code: first["code"].as_i64().unwrap_or(0), message: first["message"].as_str().unwrap_or("sem detalhes").to_string() })
    }

    fn get(&self, path: &str) -> std::result::Result<Value, Failure> {
        Self::read(self.request("GET", path).call())
    }

    fn send(&self, method: &str, path: &str, body: &Value) -> std::result::Result<Value, Failure> {
        Self::read(self.request(method, path).send_json(body))
    }

    fn delete(&self, path: &str) -> std::result::Result<Value, Failure> {
        Self::read(self.request("DELETE", path).call())
    }

    fn upload(&self, path: &str, metadata: &Value, script: &str) -> std::result::Result<Value, Failure> {
        let boundary = format!("telinha{}", random_token().unwrap_or_else(|_| "0123456789abcdef".into()));
        let mut body = Vec::new();
        let mut part = |name: &str, kind: &str, content: &[u8]| {
            body.extend_from_slice(format!("--{boundary}\r\ncontent-disposition: form-data; name=\"{name}\"; filename=\"{name}\"\r\ncontent-type: {kind}\r\n\r\n").as_bytes());
            body.extend_from_slice(content);
            body.extend_from_slice(b"\r\n");
        };
        part("metadata", "application/json", metadata.to_string().as_bytes());
        part("worker.js", "application/javascript+module", script.as_bytes());
        body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
        Self::read(self.request("PUT", path).set("content-type", &format!("multipart/form-data; boundary={boundary}")).send_bytes(&body))
    }
}

fn account(cloudflare: &Cloudflare) -> Result<(String, String)> {
    let accounts = cloudflare.get("/accounts?per_page=50")?;
    let list = accounts.as_array().cloned().unwrap_or_default();
    let first = list.first().context("Esse token não dá acesso a nenhuma conta da Cloudflare. Crie o token de novo com as permissões pedidas.")?;
    Ok((first["id"].as_str().unwrap_or_default().to_string(), first["name"].as_str().unwrap_or_default().to_string()))
}

fn subdomain(cloudflare: &Cloudflare, account: &str) -> Result<Option<String>> {
    match cloudflare.get(&format!("/accounts/{account}/workers/subdomain")) {
        Ok(result) => Ok(result["subdomain"].as_str().filter(|name| !name.is_empty()).map(str::to_string)),
        Err(failure) if failure.status == 404 => Ok(None),
        Err(failure) => Err(failure.into()),
    }
}

fn script(cloudflare: &Cloudflare, account: &str) -> Result<Option<Value>> {
    let scripts = cloudflare.get(&format!("/accounts/{account}/workers/scripts"))?;
    Ok(scripts.as_array().and_then(|list| list.iter().find(|item| item["id"] == name()).cloned()))
}

fn bucket(cloudflare: &Cloudflare, account: &str) -> Result<Option<bool>> {
    match cloudflare.get(&format!("/accounts/{account}/r2/buckets/{}", name())) {
        Ok(_) => Ok(Some(true)),
        Err(failure) if failure.code == 10042 => Ok(None),
        Err(failure) if matches!(failure.status, 400 | 403 | 404) => Ok(Some(false)),
        Err(failure) => Err(failure.into()),
    }
}

pub fn valid_subdomain(value: &str) -> bool {
    let fits = (3..=63).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    fits && !value.starts_with('-') && !value.ends_with('-')
}

pub fn inspect(token: &str) -> Result<Account> {
    let cloudflare = Cloudflare::new(token)?;
    let (id, name) = account(&cloudflare)?;
    let subdomain = subdomain(&cloudflare, &id)?;
    let deployed = script(&cloudflare, &id)?.is_some();
    let bucket = bucket(&cloudflare, &id)?;
    Ok(Account { id, name, subdomain, deployed, storage: bucket == Some(true), storage_enabled: bucket.is_some() })
}

fn database(cloudflare: &Cloudflare, account: &str) -> Result<String> {
    let found = cloudflare.get(&format!("/accounts/{account}/d1/database?name={}&per_page=100", name()))?;
    let existing = found.as_array().and_then(|list| list.iter().find(|item| item["name"] == name()).cloned());
    let database = match existing {
        Some(database) => database,
        None => cloudflare.send("POST", &format!("/accounts/{account}/d1/database"), &json!({ "name": name() }))?,
    };
    database["uuid"].as_str().map(str::to_string).context("a Cloudflare não devolveu o banco de dados")
}

fn migrate(cloudflare: &Cloudflare, account: &str, database: &str, migrations: &[(&str, &str)]) -> Result<()> {
    let path = format!("/accounts/{account}/d1/database/{database}/query");
    let query = |sql: &str| cloudflare.send("POST", &path, &json!({ "sql": sql }));
    query("CREATE TABLE IF NOT EXISTS d1_migrations (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT UNIQUE, applied_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP NOT NULL)")?;
    let applied = query("SELECT name FROM d1_migrations")?;
    let done: Vec<String> = applied[0]["results"].as_array().map(|rows| rows.iter().filter_map(|row| row["name"].as_str().map(str::to_string)).collect()).unwrap_or_default();
    for (file, sql) in migrations {
        if done.iter().any(|name| name.as_str() == *file) {
            continue;
        }
        if !file.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.')) {
            bail!("migração com nome inválido: {file}");
        }
        let sql = sql.trim().trim_end_matches(';');
        query(&format!("{sql};\nINSERT INTO d1_migrations (name) VALUES ('{file}');")).with_context(|| format!("a migração {file} falhou"))?;
    }
    Ok(())
}

fn storage(cloudflare: &Cloudflare, account: &str) -> Result<()> {
    if bucket(cloudflare, account)? == Some(true) {
        return Ok(());
    }
    match cloudflare.send("POST", &format!("/accounts/{account}/r2/buckets"), &json!({ "name": name() })) {
        Ok(_) => Ok(()),
        Err(failure) => bail!("Não foi possível criar o armazenamento R2. Ative o R2 no painel da Cloudflare (ele pede um cartão) e tente de novo, ou continue sem imagens no chat. ({})", failure.message),
    }
}

fn realtime(cloudflare: &Cloudflare, account: &str) -> Result<(String, String)> {
    let app = cloudflare.send("POST", &format!("/accounts/{account}/calls/apps"), &json!({ "name": name() }))?;
    let id = app["uid"].as_str().context("a Cloudflare não devolveu o app de transmissão")?;
    let secret = app["secret"].as_str().context("a Cloudflare não devolveu a chave do app de transmissão")?;
    Ok((id.to_string(), secret.to_string()))
}

fn secrets(cloudflare: &Cloudflare, account: &str) -> Result<Vec<String>> {
    let list = cloudflare.get(&format!("/accounts/{account}/workers/scripts/{}/secrets", name()))?;
    Ok(list.as_array().map(|items| items.iter().filter_map(|item| item["name"].as_str().map(str::to_string)).collect()).unwrap_or_default())
}

fn wait_online(server: &str, build: &str) -> Result<server::Meta> {
    let started = Instant::now();
    loop {
        if let Ok(meta) = server::check(server) {
            if meta.build == build {
                return Ok(meta);
            }
        }
        if started.elapsed() > Duration::from_secs(360) {
            bail!("O servidor foi criado, mas ainda não respondeu em {server}. Um endereço novo pode levar alguns minutos para entrar no ar; espere um pouco e tente de novo.");
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

pub fn deploy(bundle: &Bundle, options: &Options, mut progress: impl FnMut(Step)) -> Result<Deployed> {
    let cloudflare = Cloudflare::new(&options.token)?;
    progress(Step::Account);
    let (account, _) = account(&cloudflare)?;

    progress(Step::Subdomain);
    let subdomain = match subdomain(&cloudflare, &account)? {
        Some(subdomain) => subdomain,
        None => {
            let wanted = options.subdomain.as_deref().map(str::trim).filter(|value| valid_subdomain(value)).context("Escolha um nome para o endereço da comunidade: de 3 a 63 letras minúsculas, números ou hífens.")?;
            let created = cloudflare.send("PUT", &format!("/accounts/{account}/workers/subdomain"), &json!({ "subdomain": wanted })).map_err(|failure| anyhow!("Esse nome de endereço não pôde ser usado; tente outro. ({})", failure.message))?;
            created["subdomain"].as_str().unwrap_or(wanted).to_string()
        }
    };

    progress(Step::Database);
    let database = database(&cloudflare, &account)?;
    progress(Step::Migrations);
    migrate(&cloudflare, &account, &database, bundle.migrations)?;

    progress(Step::Storage);
    if options.storage {
        storage(&cloudflare, &account)?;
    }

    let existing = script(&cloudflare, &account)?;
    let known = if existing.is_some() { secrets(&cloudflare, &account)? } else { Vec::new() };
    let has = |secret: &str| known.iter().any(|name| name == secret);
    let secret = |name: &str, text: &str| json!({ "type": "secret_text", "name": name, "text": text });
    let mut bindings = vec![
        json!({ "type": "d1", "name": "DB", "id": database }),
        json!({ "type": "durable_object_namespace", "name": "ROOMS", "class_name": "Room" }),
        json!({ "type": "durable_object_namespace", "name": "USAGE", "class_name": "Usage" }),
        json!({ "type": "plain_text", "name": "CF_ACCOUNT_ID", "text": account }),
        secret("CF_ANALYTICS_TOKEN", &cloudflare.token),
    ];
    if options.storage {
        bindings.push(json!({ "type": "r2_bucket", "name": "DOWNLOADS", "bucket_name": name() }));
    }
    progress(Step::Realtime);
    if !has("REALTIME_APP_ID") || !has("REALTIME_APP_SECRET") {
        let (id, key) = realtime(&cloudflare, &account)?;
        bindings.push(secret("REALTIME_APP_ID", &id));
        bindings.push(secret("REALTIME_APP_SECRET", &key));
    }
    let bootstrap_token = random_token()?;
    bindings.push(secret("BOOTSTRAP_TOKEN", &bootstrap_token));
    let klipy = options.klipy_key.as_deref().map(str::trim);
    if let Some(key) = klipy.filter(|key| !key.is_empty()) {
        bindings.push(secret("KLIPY_API_KEY", key));
    }

    progress(Step::Worker);
    let mut metadata = json!({ "main_module": "worker.js", "compatibility_date": compatibility_date(), "bindings": bindings, "keep_bindings": ["secret_text"] });
    let migrated = existing.as_ref().is_some_and(|script| script["migration_tag"] == "v1");
    if !migrated {
        metadata["migrations"] = json!({ "new_tag": "v1", "new_sqlite_classes": ["Room", "Usage"] });
    }
    let path = format!("/accounts/{account}/workers/scripts/{}", name());
    cloudflare.upload(&path, &metadata, bundle.script)?;
    if klipy == Some("") && has("KLIPY_API_KEY") {
        cloudflare.delete(&format!("{path}/secrets/KLIPY_API_KEY"))?;
    }
    cloudflare.send("POST", &format!("{path}/subdomain"), &json!({ "enabled": true, "previews_enabled": false }))?;

    progress(Step::Online);
    let server = format!("https://{}.{subdomain}.workers.dev", name());
    let meta = wait_online(&server, bundle.build)?;
    Ok(Deployed { server, bootstrap_token, claimed: meta.claimed, features: meta.features })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_subdomains() {
        assert!(valid_subdomain("minha-turma"));
        assert!(valid_subdomain("abc"));
        assert!(!valid_subdomain("ab"));
        assert!(!valid_subdomain("-turma"));
        assert!(!valid_subdomain("Turma"));
        assert!(!valid_subdomain("minha turma"));
    }

    #[test]
    fn refuses_bad_tokens() {
        assert!(Cloudflare::new(" ").is_err());
        assert!(Cloudflare::new("a b").is_err());
        assert!(Cloudflare::new(" abc ").is_ok());
    }
}
