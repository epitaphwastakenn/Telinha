//! Release notes bundled from `CHANGELOG.md` at build time.

use sealscreen_cloud::update::is_newer;

const SOURCE: &str = include_str!("../../../CHANGELOG.md");

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Section {
    New,
    Improved,
    Fixed,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub title: Option<String>,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub date: String,
    pub headline: String,
    pub sections: Vec<(Section, Vec<Item>)>,
}

fn parse_item(line: &str) -> Item {
    // "**Título** — descrição" or plain text.
    if let Some(rest) = line.strip_prefix("**")
        && let Some((title, text)) = rest.split_once("**")
    {
        let text = text.trim_start_matches([' ', '—', '-', ':']).trim();
        return Item {
            title: Some(title.trim().to_string()),
            text: text.to_string(),
        };
    }
    Item {
        title: None,
        text: line.to_string(),
    }
}

pub fn parse(source: &str) -> Vec<Release> {
    let mut releases: Vec<Release> = Vec::new();
    let mut in_comment = false;
    for line in source.lines().map(str::trim) {
        if in_comment {
            in_comment = !line.contains("-->");
            continue;
        }
        if line.starts_with("<!--") {
            in_comment = !line.contains("-->");
            continue;
        }
        if let Some(header) = line.strip_prefix("## ") {
            let (version, date) = header.split_once('·').unwrap_or((header, ""));
            releases.push(Release {
                version: version.trim().to_string(),
                date: date.trim().to_string(),
                headline: String::new(),
                sections: Vec::new(),
            });
            continue;
        }
        let Some(release) = releases.last_mut() else {
            continue;
        };
        if let Some(headline) = line.strip_prefix("> ") {
            release.headline = headline.trim().to_string();
        } else if let Some(name) = line.strip_prefix("### ") {
            let section = match name.trim().to_lowercase().as_str() {
                "novidades" => Section::New,
                "melhorias" => Section::Improved,
                _ => Section::Fixed,
            };
            release.sections.push((section, Vec::new()));
        } else if let Some(item) = line.strip_prefix("- ")
            && let Some((_, items)) = release.sections.last_mut()
        {
            items.push(parse_item(item.trim()));
        }
    }
    releases
}

pub fn releases() -> Vec<Release> {
    parse(SOURCE)
}

/// Releases newer than `since` (all of them when `None`), newest first.
pub fn since(since: Option<&str>) -> Vec<Release> {
    releases()
        .into_iter()
        .filter(|release| since.is_none_or(|since| is_newer(&release.version, since)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_changelog_covers_the_current_version() {
        let releases = releases();
        assert_eq!(releases[0].version, crate::updater::VERSION);
        for release in &releases {
            assert!(!release.headline.is_empty(), "{} sem destaque", release.version);
            assert!(!release.sections.is_empty(), "{} sem seções", release.version);
        }
    }

    #[test]
    fn parses_cards_and_bullets() {
        let releases = parse(
            "<!--\n## ignorado\n-->\n## 1.0.0 · 01/01/2027\n> Destaque\n### Novidades\n- **Título** — Descrição longa\n### Correções\n- Um bug\n## 0.9.0\n> Antiga\n### Melhorias\n- Algo",
        );
        assert_eq!(releases.len(), 2);
        assert_eq!(releases[0].date, "01/01/2027");
        let (section, items) = &releases[0].sections[0];
        assert_eq!(*section, Section::New);
        assert_eq!(items[0].title.as_deref(), Some("Título"));
        assert_eq!(items[0].text, "Descrição longa");
        assert_eq!(releases[0].sections[1].1[0].title, None);
    }

    #[test]
    fn since_filters_by_version() {
        assert!(since(Some(crate::updater::VERSION)).is_empty());
        assert_eq!(since(Some("0.0.1")).len(), releases().len());
        assert_eq!(since(None).len(), releases().len());
    }
}
