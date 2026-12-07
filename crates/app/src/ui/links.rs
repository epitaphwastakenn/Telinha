//! Links in chat messages: finding them in the text, and the text drawn with them and
//! the selection highlighted.

use gpui::{HighlightStyle, Hsla, UnderlineStyle, px};
use std::ops::Range;

/// A link in a message: where it is in the text and the address it opens.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub range: Range<usize>,
    pub url: String,
}

/// Characters that end a sentence rather than an address when they come last.
const TRAILING: &[char] = &['.', ',', '!', '?', ';', ':', '\'', '"', '*', '_', '~'];

/// The links in `text`, in order: words starting with `http://`, `https://` or `www.`,
/// without the punctuation that closes the sentence around them (a closing bracket
/// stays when the address opened one, like Wikipedia's).
pub fn find_links(text: &str) -> Vec<Link> {
    let mut links = Vec::new();
    let mut search = 0;
    while search < text.len() {
        let rest = &text[search..];
        let Some(start) = ["https://", "http://", "www."]
            .iter()
            .filter_map(|prefix| rest.find(prefix))
            .min()
            .map(|offset| search + offset)
        else {
            break;
        };
        // Only at the start of a word (or after an opening bracket or quote).
        let boundary = text[..start]
            .chars()
            .next_back()
            .is_none_or(|c| c.is_whitespace() || "([{<\"'".contains(c));
        let end = text[start..]
            .find(|c: char| c.is_whitespace() || c == '<' || c == '>')
            .map_or(text.len(), |offset| start + offset);
        let mut word = &text[start..end];
        loop {
            let trimmed = word.trim_end_matches(TRAILING);
            let unbalanced = |open: char, close: char| {
                trimmed.ends_with(close) && trimmed.matches(open).count() < trimmed.matches(close).count()
            };
            let trimmed = if unbalanced('(', ')') || unbalanced('[', ']') || unbalanced('{', '}') {
                &trimmed[..trimmed.len() - 1]
            } else {
                trimmed
            };
            if trimmed.len() == word.len() {
                break;
            }
            word = trimmed;
        }
        let address = word
            .strip_prefix("https://")
            .or_else(|| word.strip_prefix("http://"))
            .unwrap_or(word);
        // An address needs a host with a dot in it, after the prefix.
        let host = address.split(['/', '?', '#']).next().unwrap_or_default();
        if boundary && host.contains('.') && !host.starts_with('.') && !host.ends_with('.') {
            let url = if word.starts_with("www.") { format!("https://{word}") } else { word.to_string() };
            links.push(Link { range: start..start + word.len(), url });
            search = start + word.len();
        } else {
            search = start + 1;
        }
        while !text.is_char_boundary(search) {
            search += 1;
        }
    }
    links
}

/// Ranges of `text` with their look: the links (`hovered` underlined), the mentions
/// (each with its own look), and over them the selection, split so no two overlap (as
/// `StyledText::with_highlights` needs).
pub fn highlights(
    links: &[Link],
    hovered: Option<usize>,
    mentions: &[(Range<usize>, HighlightStyle)],
    selection: Option<Range<usize>>,
    link_color: Hsla,
    selection_color: Hsla,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut cuts: Vec<usize> = links
        .iter()
        .map(|l| &l.range)
        .chain(mentions.iter().map(|(range, _)| range))
        .flat_map(|range| [range.start, range.end])
        .collect();
    if let Some(selection) = &selection {
        cuts.extend([selection.start, selection.end]);
    }
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .filter_map(|pair| {
            let piece = pair[0]..pair[1];
            let inside = |range: &Range<usize>| range.start <= piece.start && piece.end <= range.end;
            let link = links.iter().position(|l| inside(&l.range));
            let mention = mentions.iter().find(|(range, _)| inside(range)).map(|(_, style)| *style);
            let selected = selection.as_ref().is_some_and(inside);
            if link.is_none() && mention.is_none() && !selected {
                return None;
            }
            let mut style = mention.unwrap_or_default();
            if let Some(link) = link {
                style.color = Some(link_color);
                if hovered == Some(link) {
                    style.underline = Some(UnderlineStyle {
                        thickness: px(1.),
                        color: Some(link_color),
                        wavy: false,
                    });
                }
            }
            if selected {
                style.background_color = Some(selection_color);
            }
            Some((piece, style))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(text: &str) -> Vec<String> {
        find_links(text).into_iter().map(|l| l.url).collect()
    }

    #[test]
    fn finds_links_among_words() {
        let text = "olha https://x.com/a/status/1 e www.youtube.com/watch?v=fAQ";
        assert_eq!(urls(text), ["https://x.com/a/status/1", "https://www.youtube.com/watch?v=fAQ"]);
        let links = find_links(text);
        assert_eq!(&text[links[0].range.clone()], "https://x.com/a/status/1");
    }

    #[test]
    fn leaves_the_sentence_punctuation_out() {
        assert_eq!(urls("viu https://example.com/a."), ["https://example.com/a"]);
        assert_eq!(urls("(https://example.com/b)"), ["https://example.com/b"]);
        assert_eq!(
            urls("https://en.wikipedia.org/wiki/Rust_(language)!"),
            ["https://en.wikipedia.org/wiki/Rust_(language)"]
        );
        assert_eq!(urls("<https://example.com/c>"), ["https://example.com/c"]);
    }

    #[test]
    fn needs_a_host_and_a_word_start() {
        assert!(urls("https:// nada").is_empty());
        assert!(urls("abchttps://example.com").is_empty());
        assert!(urls("www. solto").is_empty());
        assert_eq!(urls("ação https://exemplo.com.br/ç"), ["https://exemplo.com.br/ç"]);
    }

    #[test]
    fn highlights_never_overlap() {
        let links = find_links("a https://example.com b");
        let link_color = gpui::red();
        let selection_color = gpui::blue();
        let pieces = highlights(&links, Some(0), &[], Some(0..6), link_color, selection_color);
        let ranges: Vec<_> = pieces.iter().map(|(r, _)| r.clone()).collect();
        assert_eq!(ranges, [0..2, 2..6, 6..21]);
        assert!(pieces[1].1.background_color.is_some() && pieces[1].1.color.is_some());
        assert!(pieces[2].1.background_color.is_none() && pieces[2].1.underline.is_some());
    }

    #[test]
    fn mentions_keep_their_look_under_the_selection() {
        let mention = HighlightStyle { color: Some(gpui::green()), background_color: Some(gpui::yellow()), ..Default::default() };
        let pieces = highlights(&[], None, &[(3..8, mention)], Some(5..10), gpui::red(), gpui::blue());
        let ranges: Vec<_> = pieces.iter().map(|(r, _)| r.clone()).collect();
        assert_eq!(ranges, [3..5, 5..8, 8..10]);
        assert_eq!(pieces[0].1.background_color, Some(gpui::yellow()));
        assert_eq!(pieces[1].1.background_color, Some(gpui::blue()));
        assert_eq!(pieces[1].1.color, Some(gpui::green()));
        assert_eq!(pieces[2].1.color, None);
    }
}
