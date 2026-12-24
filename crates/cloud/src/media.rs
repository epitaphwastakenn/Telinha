//! Downloads GIFs for animated avatars from Tenor share links or direct URLs.

use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::BTreeMap,
    io::Read,
    sync::{Arc, Mutex, OnceLock, PoisonError},
    time::{Duration, Instant},
};

const MAX_GIF_BYTES: u64 = 16_000_000;
#[allow(non_upper_case_globals)]
const recentBytes: usize = 16 << 20;
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Telinha";

pub struct Flights<T>(Mutex<BTreeMap<String, Arc<OnceLock<T>>>>);

impl<T> Default for Flights<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Flights<T> {
    pub const fn new() -> Self {
        Self(Mutex::new(BTreeMap::new()))
    }

    fn going(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Arc<OnceLock<T>>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T: Clone> Flights<T> {
    pub fn run(&self, name: &str, work: impl FnOnce() -> T) -> T {
        let flight = self.going().entry(name.to_string()).or_default().clone();
        let answer = flight.get_or_init(work).clone();
        let mut going = self.going();
        if going.get(name).is_some_and(|current| Arc::ptr_eq(current, &flight)) {
            going.remove(name);
        }
        answer
    }
}

fn agent() -> ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT
        .get_or_init(|| {
            crate::net::builder()
                .max_idle_connections_per_host(4)
                .timeout_connect(Duration::from_secs(6))
                .timeout_read(Duration::from_secs(20))
                .user_agent(USER_AGENT)
                .resolver(crate::guard::public_addresses)
                .build()
        })
        .clone()
}

fn is_tenor_media(url: &str) -> bool {
    url.split('/')
        .nth(2)
        .is_some_and(|host| host.ends_with(".tenor.com") && host != "www.tenor.com")
}

/// Finds the GIF behind a Tenor page (its `og:image`/`contentUrl` point at media.tenor.com).
fn gif_from_tenor_page(html: &str) -> Option<String> {
    html.match_indices("https://")
        .map(|(start, _)| {
            let rest = &html[start..];
            let end = rest.find(['"', '\'', ' ', '<', '>', '\\']).unwrap_or(rest.len());
            &rest[..end]
        })
        .find(|candidate| is_tenor_media(candidate) && candidate.ends_with(".gif"))
        .map(str::to_string)
}

/// Resolves `url` (a Tenor share link like `tenor.com/view/…`, a Tenor or Klipy media
/// link, or any direct `.gif`) and returns the GIF bytes (or an animated WebP's, as
/// Klipy also serves).
pub fn fetch_gif(url: &str) -> Result<Vec<u8>> {
    let url = url.trim();
    let url = if url.starts_with("http://") || url.starts_with("https://") {
        url.to_string()
    } else {
        format!("https://{url}")
    };
    ensure!(url.starts_with("https://"), "use um link https");
    let host = url.split('/').nth(2).unwrap_or_default().to_lowercase();
    // Klipy's pages sit behind a browser check, so only its media links can be read.
    if host == "klipy.com" || host == "www.klipy.com" {
        bail!(
            "links de página do Klipy não abrem fora do navegador: use Buscar no Klipy, ou clique com o botão direito no GIF e copie o endereço da imagem"
        );
    }
    let gif_url = if host == "tenor.com" || host == "www.tenor.com" || host == "tenor.co" {
        let html = agent()
            .get(&url)
            .call()
            .context("não foi possível abrir o link do Tenor")?
            .into_string()?;
        gif_from_tenor_page(&html).context("não encontrei o GIF nessa página do Tenor")?
    } else {
        url
    };
    let response = agent()
        .get(&gif_url)
        .call()
        .context("não foi possível baixar o GIF")?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_GIF_BYTES + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX_GIF_BYTES, "o GIF é grande demais (máximo 16 MB)");
    let webp = bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP";
    if !(bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") || webp) {
        bail!("o link não aponta para um GIF");
    }
    Ok(bytes)
}

#[derive(Default)]
struct Recent {
    kept: Vec<(String, Instant, Arc<Vec<u8>>)>,
    sweeping: bool,
}

impl Recent {
    fn find(&mut self, url: &str, now: Instant) -> Option<Arc<Vec<u8>>> {
        let at = self.kept.iter().position(|(kept, ..)| kept == url)?;
        let (url, _, bytes) = self.kept.remove(at);
        self.kept.push((url, now, bytes.clone()));
        Some(bytes)
    }

    fn keep(&mut self, url: &str, bytes: &Arc<Vec<u8>>, now: Instant) {
        self.kept.retain(|(kept, ..)| kept != url);
        self.kept.push((url.to_string(), now, bytes.clone()));
        let mut held: usize = self.kept.iter().map(|(.., bytes)| bytes.len()).sum();
        while held > recentBytes {
            held -= self.kept.remove(0).2.len();
        }
    }

    fn forget_old(&mut self, now: Instant) {
        self.kept.retain(|&(_, used, _)| now.duration_since(used) < Duration::from_secs(60));
    }
}

fn recent() -> std::sync::MutexGuard<'static, Recent> {
    #[allow(non_upper_case_globals)]
    static recentMedia: Mutex<Recent> = Mutex::new(Recent { kept: Vec::new(), sweeping: false });
    recentMedia.lock().unwrap_or_else(PoisonError::into_inner)
}

fn sweep() {
    if std::mem::replace(&mut recent().sweeping, true) {
        return;
    }
    std::thread::spawn(|| {
        loop {
            std::thread::sleep(Duration::from_secs(30));
            let mut recent = recent();
            recent.forget_old(Instant::now());
            if recent.kept.is_empty() {
                recent.sweeping = false;
                return;
            }
        }
    });
}

/// Downloads a chat GIF (or its picker preview); only https, at most `max_bytes`.
pub fn fetch_media(url: &str, max_bytes: u64) -> Result<Vec<u8>> {
    #[allow(non_upper_case_globals)]
    static loading: Flights<Result<Arc<Vec<u8>>, String>> = Flights::new();
    ensure!(url.starts_with("https://"), "endereço de mídia inválido");
    let loaded = loading.run(&format!("{max_bytes}|{url}"), || {
        if let Some(bytes) = recent().find(url, Instant::now()) {
            return Ok(bytes);
        }
        let bytes = Arc::new(download(url, max_bytes).map_err(|error| format!("{error:#}"))?);
        recent().keep(url, &bytes, Instant::now());
        sweep();
        Ok(bytes)
    });
    let bytes = loaded.map_err(anyhow::Error::msg)?;
    ensure!(bytes.len() as u64 <= max_bytes, "GIF grande demais");
    Ok(Arc::unwrap_or_clone(bytes))
}

fn download(url: &str, max_bytes: u64) -> Result<Vec<u8>> {
    let response = agent().get(url).call().context("não foi possível baixar o GIF")?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(max_bytes + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= max_bytes, "GIF grande demais");
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_asked_for_at_once_runs_once() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let (flights, runs) = (Flights::new(), AtomicUsize::new(0));
        let work = || {
            std::thread::sleep(Duration::from_millis(150));
            runs.fetch_add(1, Ordering::SeqCst)
        };
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| assert_eq!(flights.run("a", work), 0));
            }
        });
        assert_eq!(flights.run("a", work), 1);
        assert!(flights.going().is_empty());
    }

    #[test]
    fn media_stays_a_minute_after_its_last_use_within_the_budget() {
        let (mut recent, start) = (Recent::default(), Instant::now());
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let bytes = |size: usize| Arc::new(vec![0u8; size]);
        recent.keep("a", &bytes(9 << 20), at(0));
        recent.keep("b", &bytes(5 << 20), at(1));
        assert!(recent.find("a", at(40)).is_some());
        recent.keep("c", &bytes(4 << 20), at(41));
        assert!(recent.find("b", at(41)).is_none());
        assert!(recent.find("a", at(41)).is_some() && recent.find("c", at(50)).is_some());
        recent.forget_old(at(105));
        assert!(recent.find("a", at(105)).is_none() && recent.find("c", at(105)).is_some());
        recent.keep("big", &bytes(17 << 20), at(106));
        assert!(recent.kept.is_empty());
    }

    #[test]
    fn extracts_gif_from_tenor_markup() {
        let html = r#"<meta property="og:image" content="https://media1.tenor.com/m/AbC123/cat-dance.gif"><link href="https://tenor.com/x.css">"#;
        assert_eq!(
            gif_from_tenor_page(html).as_deref(),
            Some("https://media1.tenor.com/m/AbC123/cat-dance.gif")
        );
        assert!(gif_from_tenor_page("<a href='https://tenor.com/view/x'>").is_none());
    }
}
