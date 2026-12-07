//! Mentions, like Discord's: `@Name` typed in the composer is sent as `<@id>`, so it
//! keeps pointing at the person after they rename, and every app shows it as a
//! highlighted "@Name" that pings them.

use crate::ui::emoji::fold;
use std::ops::Range;

/// Someone who can be mentioned in the open chat.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub username: String,
}

/// A mention in the text as shown: where its "@Name" is, and whose.
#[derive(Clone, Debug, PartialEq)]
pub struct Mention {
    pub range: Range<usize>,
    pub user: String,
}

/// Characters that may come right before the `@` of a mention.
const OPENERS: &str = "([{\"'";

/// The `<@id>` tokens of `content`, with where each one is.
fn tokens(content: &str) -> impl Iterator<Item = (Range<usize>, &str)> {
    let mut search = 0;
    std::iter::from_fn(move || {
        while let Some(offset) = content.get(search..)?.find("<@") {
            let start = search + offset;
            let rest = &content[start + 2..];
            match rest.find('>') {
                Some(len)
                    if (1..=64).contains(&len)
                        && rest[..len].chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') =>
                {
                    search = start + 2 + len + 1;
                    return Some((start..search, &rest[..len]));
                }
                _ => search = start + 2,
            }
        }
        None
    })
}

/// Whether `content` mentions `user`.
pub fn mentions(content: &str, user: &str) -> bool {
    tokens(content).any(|(_, id)| id == user)
}

/// `content` as shown: each `<@id>` becomes "@Name", with `name` giving the name of an
/// id ("alguém" for people the app does not know).
pub fn render(content: &str, name: impl Fn(&str) -> Option<String>) -> (String, Vec<Mention>) {
    let mut text = String::with_capacity(content.len());
    let mut found = Vec::new();
    let mut last = 0;
    for (range, id) in tokens(content) {
        text.push_str(&content[last..range.start]);
        let start = text.len();
        text.push('@');
        text.push_str(&name(id).unwrap_or_else(|| "alguém".into()));
        found.push(Mention { range: start..text.len(), user: id.to_string() });
        last = range.end;
    }
    text.push_str(&content[last..]);
    (text, found)
}

/// How many bytes of `text` spell `word` (ignoring case), when the word ends there.
fn spelled(text: &str, word: &str) -> Option<usize> {
    let mut chars = text.char_indices();
    for expected in word.chars() {
        let (_, c) = chars.next()?;
        if !c.to_lowercase().eq(expected.to_lowercase()) {
            return None;
        }
    }
    let end = chars.next().map_or(text.len(), |(i, _)| i);
    let ends_word = text[end..].chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
    ends_word.then_some(end)
}

/// The draft as it is sent: every "@Name" or "@username" of someone in `people` (the
/// longest one that fits) becomes `<@id>`. An `@` inside a word (an e-mail) stays.
pub fn encode(text: &str, people: &[Person]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut index = 0;
    while let Some(offset) = text[index..].find('@') {
        let at = index + offset;
        index = at + 1;
        let starts_word = text[..at].chars().next_back().is_none_or(|c| c.is_whitespace() || OPENERS.contains(c));
        if !starts_word {
            continue;
        }
        let after = &text[at + 1..];
        let best = people
            .iter()
            .flat_map(|person| [&person.name, &person.username].map(|word| (person, word)))
            .filter(|(_, word)| !word.is_empty())
            .filter_map(|(person, word)| spelled(after, word).map(|len| (len, person)))
            .max_by_key(|(len, _)| *len);
        if let Some((len, person)) = best {
            out.push_str(&text[copied..at]);
            out.push_str(&format!("<@{}>", person.id));
            copied = at + 1 + len;
            index = copied;
        }
    }
    out.push_str(&text[copied..]);
    out
}

/// The `@partial` being typed at the end of `before` (the text before the caret): what
/// follows the `@`, when the `@` starts a word and no space came after it.
pub fn typed(before: &str) -> Option<&str> {
    let at = before.rfind('@')?;
    let partial = &before[at + 1..];
    let starts_word = before[..at].chars().next_back().is_none_or(|c| c.is_whitespace() || OPENERS.contains(c));
    (starts_word && !partial.contains(char::is_whitespace) && partial.chars().count() <= 32).then_some(partial)
}

/// People whose name or username has `partial` (case and accents ignored): the ones
/// starting with it first, then by name.
pub fn matching<'a>(people: &'a [Person], partial: &str, max: usize) -> Vec<&'a Person> {
    let query = fold(partial);
    let mut found: Vec<(bool, String, &Person)> = people
        .iter()
        .filter_map(|person| {
            let (name, username) = (fold(&person.name), fold(&person.username));
            let starts = name.starts_with(&query)
                || username.starts_with(&query)
                || name.split_whitespace().any(|word| word.starts_with(&query));
            (starts || name.contains(&query) || username.contains(&query)).then_some((!starts, name, person))
        })
        .collect();
    found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    found.into_iter().take(max).map(|(_, _, person)| person).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn people() -> Vec<Person> {
        let person = |id: &str, name: &str, username: &str| Person {
            id: id.into(),
            name: name.into(),
            username: username.into(),
        };
        vec![person("a1", "Ana", "ana"), person("b2", "Ana Clara", "aninha"), person("c3", "João", "jao")]
    }

    #[test]
    fn sends_names_as_ids() {
        let people = people();
        assert_eq!(encode("oi @Ana e @ana clara!", &people), "oi <@a1> e <@b2>!");
        assert_eq!(encode("@joão, @JAO vem", &people), "<@c3>, <@c3> vem");
        assert_eq!(encode("(@aninha) ana@ana.com @anab @", &people), "(<@b2>) ana@ana.com @anab @");
    }

    #[test]
    fn shows_ids_as_names() {
        let name = |id: &str| (id == "a1").then(|| "Ana".to_string());
        let (text, found) = render("oi <@a1>, <@zz>! <@> <@a b>", name);
        assert_eq!(text, "oi @Ana, @alguém! <@> <@a b>");
        assert_eq!(&text[found[0].range.clone()], "@Ana");
        assert_eq!(&text[found[1].range.clone()], "@alguém");
        assert_eq!(found[1].user, "zz");
        assert!(mentions("e aí <@a1>", "a1"));
        assert!(!mentions("e aí <@a12>", "a1"));
        let people = people();
        assert_eq!(encode(&render("<@b2> e <@c3>", |id| people.iter().find(|p| p.id == id).map(|p| p.name.clone())).0, &people), "<@b2> e <@c3>");
    }

    #[test]
    fn suggests_while_typing() {
        assert_eq!(typed("oi @an"), Some("an"));
        assert_eq!(typed("@"), Some(""));
        assert_eq!(typed("mail@an"), None);
        assert_eq!(typed("oi @ana "), None);
        let people = people();
        let names: Vec<_> = matching(&people, "an", 8).iter().map(|p| p.id.as_str()).collect();
        assert_eq!(names, ["a1", "b2"]);
        let names: Vec<_> = matching(&people, "cla", 8).iter().map(|p| p.id.as_str()).collect();
        assert_eq!(names, ["b2"]);
        assert_eq!(matching(&people, "joa", 8)[0].id, "c3");
    }
}
