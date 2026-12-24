//! Previews of links sent in the chat, like Discord's embeds: the page's title,
//! description and picture, a video that plays in place when there is one.
//!
//! Pages describe themselves with OpenGraph `<meta>` tags. Two sites need more: posts on
//! X come from fxtwitter's API (the page itself is empty without JavaScript, and its
//! video only plays there), and YouTube videos from its oEmbed endpoint.

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::Value;
use std::{collections::HashMap, io::Read, sync::OnceLock, time::Duration};

/// Read from a page before giving up on its `<head>`.
const MAX_PAGE_BYTES: usize = 192 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EmbedKind {
    /// A page with a card.
    #[default]
    Page,
    /// A link straight to an image: the picture alone.
    Image,
    /// A link straight to a video: the player alone.
    Video,
    /// A YouTube video: its card, played on YouTube.
    YouTube,
}

/// A picture or a video in an embed, with its size when known.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct EmbedMedia {
    pub url: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Embed {
    /// The link it previews.
    pub url: String,
    pub kind: EmbedKind,
    /// The site ("YouTube", "X"…).
    pub provider: Option<String>,
    pub author: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    /// The site's color, for the stripe on the left.
    pub color: Option<u32>,
    pub image: Option<EmbedMedia>,
    /// The picture is small, beside the text (summary cards), not under it.
    pub thumbnail: bool,
    /// A video file that plays in place (mp4).
    pub video: Option<EmbedMedia>,
}

fn agent() -> ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT
        .get_or_init(|| {
            crate::net::builder()
                .max_idle_connections_per_host(4)
                .timeout_connect(Duration::from_secs(6))
                .timeout_read(Duration::from_secs(12))
                .redirects(6)
                .resolver(crate::guard::public_addresses)
                .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64; compatible; TelinhaBot/1.0) Telinha")
                .build()
        })
        .clone()
}

fn read_head(mut reader: impl Read) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(32 * 1024);
    let mut chunk = [0u8; 16 * 1024];
    while bytes.len() < MAX_PAGE_BYTES {
        let want = chunk.len().min(MAX_PAGE_BYTES - bytes.len());
        let read = match reader.read(&mut chunk[..want]) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        let from = bytes.len().saturating_sub(6);
        bytes.extend_from_slice(&chunk[..read]);
        if let Some(at) = bytes[from..].windows(7).position(|w| w.eq_ignore_ascii_case(b"</head>")) {
            bytes.truncate(from + at + 7);
            break;
        }
    }
    Ok(bytes)
}

fn host_of(url: &str) -> String {
    url.split("://")
        .nth(1)
        .unwrap_or_default()
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .rsplit('@')
        .next()
        .unwrap_or_default()
        .split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// The post a link to X (or Twitter, or one of the sites that fix its embeds) shows.
fn tweet_id(url: &str) -> Option<String> {
    let host = host_of(url);
    let host = host.strip_prefix("www.").or_else(|| host.strip_prefix("mobile.")).unwrap_or(&host);
    if ![
        "x.com", "twitter.com", "fxtwitter.com", "vxtwitter.com", "fixupx.com", "fixvx.com",
        "twittpr.com",
    ]
    .contains(&host)
    {
        return None;
    }
    let path = url.split("://").nth(1)?.split_once('/')?.1;
    let mut parts = path.split(['/', '?', '#']);
    while let Some(part) = parts.next() {
        if part == "status" || part == "statuses" {
            let id = parts.next()?;
            return (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then(|| id.to_string());
        }
    }
    None
}

fn is_youtube(url: &str) -> bool {
    matches!(
        host_of(url).as_str(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtu.be"
    )
}

fn number(value: &Value) -> u32 {
    value.as_u64().unwrap_or(0) as u32
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

/// A post on X, from fxtwitter.
fn x_embed(url: &str, id: &str) -> Result<Embed> {
    let json: Value = agent()
        .get(&format!("https://api.fxtwitter.com/status/{id}"))
        .call()
        .context("não foi possível abrir o post")?
        .into_json()?;
    let tweet = &json["tweet"];
    ensure!(tweet.is_object(), "post indisponível");
    let author = &tweet["author"];
    let author = match (text(&author["name"]), text(&author["screen_name"])) {
        (Some(name), Some(handle)) => Some(format!("{name} (@{handle})")),
        (name, handle) => name.or(handle.map(|h| format!("@{h}"))),
    };
    let media = &tweet["media"];
    let video = media["videos"].as_array().and_then(|videos| videos.first());
    let photo = media["photos"].as_array().and_then(|photos| photos.first());
    let image = match (video, photo) {
        (Some(video), _) => text(&video["thumbnail_url"]).map(|url| EmbedMedia {
            url,
            width: number(&video["width"]),
            height: number(&video["height"]),
        }),
        (None, Some(photo)) => text(&photo["url"]).map(|url| EmbedMedia {
            url,
            width: number(&photo["width"]),
            height: number(&photo["height"]),
        }),
        _ => None,
    };
    Ok(Embed {
        url: url.to_string(),
        kind: EmbedKind::Page,
        provider: Some("X".into()),
        author,
        title: None,
        description: text(&tweet["text"]),
        color: Some(0x1D9BF0),
        image,
        thumbnail: false,
        video: video.and_then(|video| {
            text(&video["url"]).map(|url| EmbedMedia {
                url,
                width: number(&video["width"]),
                height: number(&video["height"]),
            })
        }),
    })
}

/// A YouTube video, from its oEmbed endpoint.
fn youtube_embed(url: &str) -> Result<Embed> {
    let json: Value = agent()
        .get("https://www.youtube.com/oembed")
        .query("format", "json")
        .query("url", url)
        .call()
        .context("vídeo indisponível")?
        .into_json()?;
    Ok(Embed {
        url: url.to_string(),
        kind: EmbedKind::YouTube,
        provider: Some("YouTube".into()),
        author: text(&json["author_name"]),
        title: text(&json["title"]),
        description: None,
        color: Some(0xFF0000),
        image: text(&json["thumbnail_url"]).map(|url| EmbedMedia {
            url,
            width: number(&json["thumbnail_width"]),
            height: number(&json["thumbnail_height"]),
        }),
        thumbnail: false,
        video: None,
    })
}

/// Undoes the HTML escapes found in attribute values and titles.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.bytes().take(12).position(|b| b == b';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" | "#39" => Some('\''),
            "nbsp" => Some(' '),
            _ => entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The attributes of the tag that starts at `tag` (just after its name), up to `>`.
fn attributes(tag: &str) -> HashMap<String, String> {
    let mut found = HashMap::new();
    let mut rest = tag;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() || rest.starts_with('>') {
            break;
        }
        let name_end = rest.find(|c: char| c == '=' || c == '>' || c.is_whitespace()).unwrap_or(rest.len());
        let name = rest[..name_end].to_ascii_lowercase();
        rest = rest[name_end..].trim_start();
        if !rest.starts_with('=') {
            if name.is_empty() {
                break;
            }
            continue;
        }
        rest = rest[1..].trim_start();
        let (value, after) = match rest.chars().next() {
            Some(quote @ ('"' | '\'')) => {
                let end = rest[1..].find(quote).map_or(rest.len(), |i| i + 1);
                (&rest[1..end], rest.get(end + 1..).unwrap_or_default())
            }
            _ => {
                let end = rest.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(rest.len());
                (&rest[..end], &rest[end..])
            }
        };
        found.insert(name, unescape(value));
        rest = after;
    }
    found
}

/// The `<meta>` tags of a page, by `property` or `name` (lowercase), and its `<title>`.
fn page_meta(html: &str) -> (HashMap<String, String>, Option<String>) {
    let lower = html.to_ascii_lowercase();
    let mut meta = HashMap::new();
    let mut from = 0;
    while let Some(at) = lower[from..].find("<meta") {
        let start = from + at + 5;
        let end = lower[start..].find('>').map_or(html.len(), |i| start + i);
        let tag = attributes(&html[start..end]);
        let key = tag.get("property").or_else(|| tag.get("name")).or_else(|| tag.get("itemprop"));
        if let (Some(key), Some(content)) = (key, tag.get("content")) {
            meta.entry(key.to_ascii_lowercase()).or_insert_with(|| content.trim().to_string());
        }
        from = end;
    }
    let title = lower.find("<title").and_then(|at| {
        let start = at + lower[at..].find('>')? + 1;
        let end = start + lower[start..].find("</title")?;
        Some(unescape(html[start..end].trim())).filter(|t| !t.is_empty())
    });
    (meta, title)
}

/// `link` as an absolute https address, seen from the page at `base`.
fn absolute(link: &str, base: &str) -> Option<String> {
    let link = link.trim();
    if link.starts_with("https://") || link.starts_with("http://") {
        return Some(link.to_string());
    }
    let scheme = if base.starts_with("http://") { "http" } else { "https" };
    if let Some(rest) = link.strip_prefix("//") {
        return Some(format!("{scheme}://{rest}"));
    }
    let origin = format!("{scheme}://{}", base.split("://").nth(1)?.split(['/', '?', '#']).next()?);
    if link.starts_with('/') {
        return Some(format!("{origin}{link}"));
    }
    None
}

fn color(value: &str) -> Option<u32> {
    let hex = value.trim().strip_prefix('#')?;
    match hex.len() {
        6 => u32::from_str_radix(hex, 16).ok(),
        3 => u32::from_str_radix(hex, 16).ok().map(|c| {
            let (r, g, b) = ((c >> 8) & 15, (c >> 4) & 15, c & 15);
            (r * 17) << 16 | (g * 17) << 8 | b * 17
        }),
        _ => None,
    }
}

/// A page's card from its tags; `None` when it says nothing worth showing.
fn page_embed(url: &str, html: &str) -> Option<Embed> {
    let (meta, page_title) = page_meta(html);
    let get = |keys: &[&str]| keys.iter().find_map(|key| meta.get(*key)).filter(|v| !v.is_empty()).cloned();
    let size = |key: &str| meta.get(key).and_then(|v| v.parse().ok()).unwrap_or(0);
    let title = get(&["og:title", "twitter:title"]).or(page_title);
    let description = get(&["og:description", "twitter:description", "description"]);
    let image = get(&["og:image:secure_url", "og:image:url", "og:image", "twitter:image", "twitter:image:src"])
        .and_then(|image| absolute(&image, url))
        .map(|image| EmbedMedia {
            url: image,
            width: size("og:image:width"),
            height: size("og:image:height"),
        });
    let video_type = get(&["og:video:type"]).unwrap_or_default();
    let video = get(&["og:video:secure_url", "og:video:url", "og:video"])
        .and_then(|video| absolute(&video, url))
        .filter(|video| video_type.starts_with("video/mp4") || video.split('?').next().is_some_and(|v| v.ends_with(".mp4")))
        .map(|video| EmbedMedia {
            url: video,
            width: size("og:video:width"),
            height: size("og:video:height"),
        });
    if title.is_none() && description.is_none() && image.is_none() {
        return None;
    }
    Some(Embed {
        url: url.to_string(),
        kind: EmbedKind::Page,
        provider: get(&["og:site_name", "application-name"]),
        author: get(&["author", "article:author"]).filter(|a| !a.starts_with("http")),
        thumbnail: video.is_none() && get(&["twitter:card"]).as_deref() == Some("summary"),
        title,
        description,
        color: get(&["theme-color"]).and_then(|c| color(&c)),
        image,
        video,
    })
}

/// The preview of `url`, or `None` when the page has nothing to show. Slow (it fetches
/// the page): run it off the UI thread.
pub fn fetch_embed(url: &str) -> Result<Option<Embed>> {
    ensure!(url.starts_with("https://") || url.starts_with("http://"), "endereço inválido");
    if let Some(id) = tweet_id(url) {
        return x_embed(url, &id).map(Some);
    }
    if is_youtube(url) {
        return youtube_embed(url).map(Some);
    }
    let response = agent()
        .get(url)
        .set("Accept", "text/html,application/xhtml+xml,image/*,video/*;q=0.9,*/*;q=0.8")
        .set("Accept-Language", "pt-BR,pt;q=0.9,en;q=0.8")
        .call()
        .context("não foi possível abrir o link")?;
    let kind = response.content_type().to_ascii_lowercase();
    let address = response.get_url().to_string();
    if kind.starts_with("image/") {
        return Ok(Some(Embed {
            url: url.to_string(),
            kind: EmbedKind::Image,
            image: Some(EmbedMedia { url: address, width: 0, height: 0 }),
            ..Embed::default()
        }));
    }
    if kind.starts_with("video/mp4") || kind.starts_with("video/quicktime") {
        return Ok(Some(Embed {
            url: url.to_string(),
            kind: EmbedKind::Video,
            video: Some(EmbedMedia { url: address, width: 0, height: 0 }),
            ..Embed::default()
        }));
    }
    if !kind.contains("html") {
        return Ok(None);
    }
    let bytes = read_head(response.into_reader())?;
    Ok(page_embed(&address, &String::from_utf8_lossy(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn finds_posts_on_x() {
        assert_eq!(
            tweet_id("https://x.com/edervolcellol/status/2106012996191277271").as_deref(),
            Some("2106012996191277271")
        );
        assert_eq!(tweet_id("https://twitter.com/a/status/12?s=20").as_deref(), Some("12"));
        assert_eq!(tweet_id("https://fxtwitter.com/i/status/5").as_deref(), Some("5"));
        assert!(tweet_id("https://x.com/edervolcellol").is_none());
        assert!(tweet_id("https://example.com/a/status/1").is_none());
        assert!(is_youtube("https://www.youtube.com/watch?v=fAQmCNWJHb8"));
        assert!(is_youtube("https://youtu.be/fAQmCNWJHb8"));
    }

    #[test]
    fn reads_a_page_card() {
        let html = r##"<html><head><title>Fallback</title>
            <meta property="og:title" content="Rust &amp; você">
            <meta name='description' content="Uma linguagem">
            <meta property="og:site_name" content="Exemplo"/>
            <meta property="og:image" content="/capa.png">
            <meta name="theme-color" content="#f60">
            <meta property="og:video" content="https://cdn.example.com/v.mp4?x=1">
            </head>"##;
        let embed = page_embed("https://example.com/post/1", html).unwrap();
        assert_eq!(embed.title.as_deref(), Some("Rust & você"));
        assert_eq!(embed.description.as_deref(), Some("Uma linguagem"));
        assert_eq!(embed.provider.as_deref(), Some("Exemplo"));
        assert_eq!(embed.image.unwrap().url, "https://example.com/capa.png");
        assert_eq!(embed.color, Some(0xFF6600));
        assert_eq!(embed.video.unwrap().url, "https://cdn.example.com/v.mp4?x=1");
        assert!(page_embed("https://a.com", "<html><body>oi</body></html>").is_none());
        let titled = page_embed("https://a.com", "<title>Só o título</title>").unwrap();
        assert_eq!(titled.title.as_deref(), Some("Só o título"));
    }

    #[test]
    fn stops_reading_at_the_head() {
        let page = format!("<html><HEAD><title>a</title></HeAd><body>{}</body>", "x".repeat(400_000));
        let head = read_head(std::io::Cursor::new(page.as_bytes())).unwrap();
        assert_eq!(head, b"<html><HEAD><title>a</title></HeAd>");
        let headless = read_head(std::io::Cursor::new(page[36..].as_bytes())).unwrap();
        assert_eq!(headless.len(), MAX_PAGE_BYTES);
    }

    #[test]
    fn unescapes_entities() {
        assert_eq!(unescape("a &lt;b&gt; &#39;c&#x27; &amp;amp; &bogus d"), "a <b> 'c' &amp; &bogus d");
        assert_eq!(unescape("tijolo & construção"), "tijolo & construção");
    }

    fn html_soup() -> impl Strategy<Value = String> {
        let piece = prop_oneof![
            4 => prop::sample::select(vec!["<meta", "<title", "</title>", "<head>", " property=", " content=", "og:title", "og:image", "theme-color", "\"", "'", "=", ">", "/", "&", "&#", "&#x", ";", "&amp;", "#", " "]).prop_map(str::to_string),
            1 => any::<String>(),
            1 => "[áçãé😀İ]{1,6}"
        ];
        prop::collection::vec(piece, 0..30).prop_map(|pieces| pieces.concat())
    }

    fn escaped(text: &str) -> String {
        text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
    }

    proptest! {
        #[test]
        fn no_page_breaks_the_reader(html in html_soup(), url in any::<String>()) {
            let _ = page_embed("https://example.com/a", &html);
            let _ = page_embed(&url, &html);
            let _ = (unescape(&html), tweet_id(&url), color(&html), absolute(&html, &url));
        }

        #[test]
        fn escaped_text_comes_back_the_same(title in "[^\\s\\p{C}]([^\\p{C}]{0,40}[^\\s\\p{C}])?") {
            prop_assert_eq!(unescape(&escaped(&title)), title.clone());
            let html = format!("<head><meta property=\"og:title\" content=\"{}\"></head>", escaped(&title));
            prop_assert_eq!(page_embed("https://example.com", &html).unwrap().title, Some(title));
        }

        #[test]
        fn text_without_entities_is_untouched(text in "[^&]{0,40}") {
            prop_assert_eq!(unescape(&text), text);
        }

        #[test]
        fn reading_stops_at_the_head_however_it_arrives(before in "[a-z<>/]{0,200}", after in "[a-z]{0,50}", size in 1usize..40) {
            struct Slow<'a>(&'a [u8], usize);
            impl Read for Slow<'_> {
                fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                    let end = self.1.min(out.len());
                    self.0.read(&mut out[..end])
                }
            }
            prop_assume!(!before.contains("</head>"));
            let page = format!("{before}</HEAD>{after}");
            let head = read_head(Slow(page.as_bytes(), size)).unwrap();
            prop_assert_eq!(head, format!("{before}</HEAD>").into_bytes());
        }
    }
}

#[cfg(test)]
mod live {
    /// Fetches real links; run with `cargo test -p sealscreen-cloud live -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn previews_real_links() {
        for url in [
            "https://x.com/edervolcellol/status/2106012996191277271",
            "https://www.youtube.com/watch?v=fAQmCNWJHb8",
            "https://github.com/crmne/spotifast",
        ] {
            println!("{url}\n  {:#?}", super::fetch_embed(url));
        }
    }
}
