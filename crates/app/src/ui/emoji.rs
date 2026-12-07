//! Emoji data for the picker, `:shortcode:` completion and jumbo emoji messages.
//! Generated from emojibase-data 16.0.3 (MIT) into `assets/emoji.tsv`: Portuguese
//! names and keywords plus Slack/Discord-style shortcodes, up to Emoji 14 so
//! Windows' Segoe UI Emoji can draw every one.

use std::sync::OnceLock;

pub struct Emoji {
    pub glyph: &'static str,
    pub category: u8,
    pub name: &'static str,
    /// Comma-separated shortcodes, e.g. `joy` or `+1,thumbsup`.
    pub codes: &'static str,
    pub tags: &'static str,
}

impl Emoji {
    /// The shortcode shown in the picker footer (`:joy:`), or the name.
    pub fn code(&self) -> String {
        self.codes
            .split(',')
            .find(|c| !c.is_empty())
            .map_or_else(|| self.name.to_string(), |c| format!(":{c}:"))
    }
}

/// Picker categories in Discord's order, with their Lucide icon.
pub const CATEGORIES: [(&str, &str); 8] = [
    ("Pessoas", "icons/smile.svg"),
    ("Natureza", "icons/leaf.svg"),
    ("Comida", "icons/pizza.svg"),
    ("Atividades", "icons/gamepad-2.svg"),
    ("Viagens", "icons/plane.svg"),
    ("Objetos", "icons/lightbulb.svg"),
    ("Símbolos", "icons/heart.svg"),
    ("Bandeiras", "icons/flag.svg"),
];

pub fn all() -> &'static [Emoji] {
    static ALL: OnceLock<Vec<Emoji>> = OnceLock::new();
    ALL.get_or_init(|| {
        include_str!("../../assets/emoji.tsv")
            .lines()
            .filter(|line| !line.starts_with('#') && !line.is_empty())
            .filter_map(|line| {
                let mut cols = line.split('\t');
                Some(Emoji {
                    glyph: cols.next()?,
                    category: cols.next()?.parse().ok()?,
                    name: cols.next()?,
                    codes: cols.next().unwrap_or(""),
                    tags: cols.next().unwrap_or(""),
                })
            })
            .collect()
    })
}

pub fn find(glyph: &str) -> Option<&'static Emoji> {
    all().iter().find(|e| e.glyph == glyph)
}

/// Lowercase without accents, so "coracao" finds "coração".
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

/// Emojis matching `query` by name, shortcode or keyword; best matches first.
pub fn search(query: &str, limit: usize) -> Vec<&'static Emoji> {
    let q = fold(query.trim().trim_matches(':'));
    if q.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(u8, usize, &Emoji)> = all()
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let codes = e.codes.to_lowercase();
            let score = if codes.split(',').any(|c| c == q) {
                0
            } else if codes.split(',').any(|c| c.starts_with(&q)) {
                1
            } else if fold(e.name).starts_with(&q) {
                2
            } else if fold(e.name).contains(&q) || codes.contains(&q) {
                3
            } else if fold(e.tags).split(' ').any(|t| t.starts_with(&q)) {
                4
            } else {
                return None;
            };
            Some((score, i, e))
        })
        .collect();
    scored.sort_by_key(|(score, i, _)| (*score, *i));
    scored.into_iter().take(limit).map(|(_, _, e)| e).collect()
}

/// Emoji for an exact shortcode (`joy`, `+1`), if any.
pub fn by_code(code: &str) -> Option<&'static Emoji> {
    let code = code.to_lowercase();
    all()
        .iter()
        .find(|e| e.codes.split(',').any(|c| c == code))
}

/// Replaces known `:shortcode:`s with their emoji, like Discord does when sending.
pub fn replace_shortcodes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(':') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find(':') {
            Some(end)
                if end > 0
                    && after[..end]
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "_+-".contains(c)) =>
            {
                if let Some(emoji) = by_code(&after[..end]) {
                    out.push_str(emoji.glyph);
                    rest = &after[end + 1..];
                    continue;
                }
                out.push(':');
                rest = after;
            }
            _ => {
                out.push(':');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The `:partial` being typed at the end of `text` (2+ characters), for completion.
pub fn typed_shortcode(text: &str) -> Option<&str> {
    let start = text.rfind(':')?;
    let partial = &text[start + 1..];
    let before_ok = text[..start]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace);
    (before_ok
        && partial.chars().count() >= 2
        && partial
            .chars()
            .all(|c| c.is_alphanumeric() || "_+-".contains(c)))
    .then_some(partial)
}

fn is_emoji_char(c: char) -> bool {
    matches!(c,
        '\u{200D}' | '\u{FE0F}' | '\u{20E3}' | '\u{00A9}' | '\u{00AE}' | '\u{2122}'
        | '\u{2139}' | '\u{24C2}' | '\u{3030}' | '\u{303D}' | '\u{3297}' | '\u{3299}'
        | '\u{2934}' | '\u{2935}'
        | '\u{2190}'..='\u{21FF}'
        | '\u{231A}'..='\u{23FF}'
        | '\u{25AA}'..='\u{27BF}'
        | '\u{2B00}'..='\u{2BFF}'
        | '\u{1F000}'..='\u{1FAFF}'
        | '\u{E0020}'..='\u{E007F}')
}

/// Messages made only of a few emojis are shown big, like on Discord.
pub fn is_jumbo(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty()
        && text.chars().all(|c| c.is_whitespace() || is_emoji_char(c))
        && text
            .chars()
            .filter(|c| !matches!(c, '\u{200D}' | '\u{FE0F}') && !c.is_whitespace())
            .count()
            <= 27
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_loads_with_categories_and_codes() {
        assert!(all().len() > 1_500);
        assert!(all().iter().all(|e| (e.category as usize) < CATEGORIES.len()));
        assert_eq!(by_code("joy").map(|e| e.glyph), Some("😂"));
        // Glyphs are fully qualified (with U+FE0F where Unicode asks for it).
        assert_eq!(by_code("+1").map(|e| e.glyph.trim_end_matches('️')), Some("👍"));
        assert_eq!(find("😂").map(Emoji::code).as_deref(), Some(":joy:"));
    }

    #[test]
    fn searches_in_portuguese_and_english() {
        assert_eq!(search("joy", 5)[0].glyph, "😂");
        assert!(search("coracao", 20).iter().any(|e| e.glyph == "❤️" || e.glyph == "❤"));
        assert!(search("kkk", 10).iter().any(|e| e.glyph == "😂"));
        assert!(search("   ", 10).is_empty());
    }

    #[test]
    fn shortcodes_are_replaced_only_when_known() {
        assert_eq!(replace_shortcodes("oi :joy: :naoexiste: 10:30"), "oi 😂 :naoexiste: 10:30");
        assert_eq!(replace_shortcodes(":+1::fire:").replace('️', ""), "👍🔥");
        assert_eq!(typed_shortcode("rindo :jo"), Some("jo"));
        assert_eq!(typed_shortcode("10:30"), None);
        assert_eq!(typed_shortcode("oi :j"), None);
    }

    #[test]
    fn jumbo_is_only_for_emoji_messages() {
        assert!(is_jumbo("😂"));
        assert!(is_jumbo(" 👍🏽 🇧🇷 👩‍💻 "));
        assert!(!is_jumbo("oi 😂"));
        assert!(!is_jumbo("12"));
        assert!(!is_jumbo(&"😂".repeat(28)));
    }
}
