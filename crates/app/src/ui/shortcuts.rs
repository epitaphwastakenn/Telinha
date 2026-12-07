//! Keyboard shortcuts the user can change (Configurações → Atalhos). A binding is kept
//! as lowercase keys joined by `-`, modifiers first: `ctrl-shift-s`, `f11`.

use crate::ui::theme::Settings;
use std::cell::RefCell;
use std::collections::BTreeMap;

/// (id saved in the settings, what it does, default keys)
pub const ACTIONS: [(&str, &str, &str); 6] = [
    ("buscar", "Buscar amigos", "ctrl-k"),
    ("pessoas", "Expandir ou recolher pessoas", "ctrl-u"),
    ("compartilhar", "Compartilhar ou parar sua tela", "ctrl-shift-s"),
    ("tela-cheia", "Tela cheia na transmissão fixada", "f11"),
    ("configuracoes", "Configurações", "ctrl-,"),
    ("perfil", "Editar perfil", "ctrl-p"),
];

thread_local! {
    /// The bindings in use, for tooltips drawn without the settings at hand.
    static BINDINGS: RefCell<BTreeMap<String, String>> = RefCell::default();
}

/// Publishes the user's bindings (from the settings, every frame).
pub fn publish(settings: &Settings) {
    BINDINGS.with(|bindings| {
        let mut bindings = bindings.borrow_mut();
        if *bindings != settings.shortcuts {
            *bindings = settings.shortcuts.clone();
        }
    });
}

/// The keys of action `id`: the user's, or the default.
pub fn keys(id: &str) -> String {
    BINDINGS
        .with(|bindings| bindings.borrow().get(id).cloned())
        .or_else(|| ACTIONS.iter().find(|(key, ..)| *key == id).map(|(.., keys)| keys.to_string()))
        .unwrap_or_default()
}

/// How a key is written on the keyboard: `ctrl` → "Ctrl", `f11` → "F11".
fn key_name(part: &str) -> String {
    match part {
        "ctrl" => "Ctrl".into(),
        "shift" => "Shift".into(),
        "alt" => "Alt".into(),
        "space" => "Espaço".into(),
        "enter" => "Enter".into(),
        "tab" => "Tab".into(),
        "up" => "↑".into(),
        "down" => "↓".into(),
        "left" => "←".into(),
        "right" => "→".into(),
        _ => part.to_uppercase(),
    }
}

/// The keys of a binding as written on the keyboard, one per key cap.
pub fn caps(keys: &str) -> Vec<String> {
    split(keys).into_iter().map(key_name).collect()
}

/// A binding as one line: "Ctrl+Shift+S".
pub fn shown(id: &str) -> String {
    caps(&keys(id)).join("+")
}

/// A binding's parts; the key itself may be `-`.
fn split(keys: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut rest = keys;
    for modifier in ["ctrl-", "shift-", "alt-"] {
        if let Some(after) = rest.strip_prefix(modifier) {
            parts.push(&modifier[..modifier.len() - 1]);
            rest = after;
        }
    }
    if !rest.is_empty() {
        parts.push(rest);
    }
    parts
}

/// A key press as a binding, when it can be one: function keys alone, anything else
/// with Ctrl or Alt (plain letters are for typing).
pub fn binding(key: &str, ctrl: bool, shift: bool, alt: bool) -> Option<String> {
    if matches!(key, "control" | "shift" | "alt" | "escape" | "backspace" | "delete" | "" | "platform") {
        return None;
    }
    let function = key.len() >= 2 && key.starts_with('f') && key[1..].chars().all(|c| c.is_ascii_digit());
    if !function && !ctrl && !alt {
        return None;
    }
    let mut keys = String::new();
    for (on, name) in [(ctrl, "ctrl-"), (shift, "shift-"), (alt, "alt-")] {
        if on {
            keys.push_str(name);
        }
    }
    keys.push_str(key);
    Some(keys)
}

/// The action bound to this key press.
pub fn action(key: &str, ctrl: bool, shift: bool, alt: bool) -> Option<&'static str> {
    let pressed = binding(key, ctrl, shift, alt)?;
    ACTIONS.iter().map(|(id, ..)| *id).find(|id| keys(id) == pressed)
}

/// Binds `keys` to action `id`; an action that had those keys gets its default back
/// (or none, when that default is these same keys). Returns that action's name.
pub fn assign(settings: &mut Settings, id: &str, keys_pressed: String) -> Option<&'static str> {
    publish(settings);
    let taken = ACTIONS.iter().find(|(other, ..)| *other != id && keys(other) == keys_pressed).map(|(other, name, _)| (*other, *name));
    let default = ACTIONS.iter().find(|(key, ..)| *key == id).map(|(.., keys)| *keys);
    if Some(keys_pressed.as_str()) == default {
        settings.shortcuts.remove(id);
    } else {
        settings.shortcuts.insert(id.to_string(), keys_pressed);
    }
    if let Some((other, _)) = taken {
        settings.shortcuts.remove(other);
        // Its default may be the very keys it just lost.
        let other_default = ACTIONS.iter().find(|(key, ..)| *key == other).map(|(.., keys)| *keys).unwrap_or("");
        if Some(other_default) == settings.shortcuts.get(id).map(String::as_str).or(default) {
            settings.shortcuts.insert(other.to_string(), String::new());
        }
    }
    publish(settings);
    taken.map(|(_, name)| name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bindings_are_written_and_read() {
        assert_eq!(binding("s", true, true, false).as_deref(), Some("ctrl-shift-s"));
        assert_eq!(binding("k", false, false, false), None);
        assert_eq!(binding("f11", false, false, false).as_deref(), Some("f11"));
        assert_eq!(caps("ctrl-shift-s"), ["Ctrl", "Shift", "S"]);
        assert_eq!(caps("ctrl--"), ["Ctrl", "-"]);
        assert_eq!(caps("ctrl-,"), ["Ctrl", ","]);
    }

    #[test]
    fn taking_keys_frees_the_other_action() {
        let mut settings = Settings::default();
        assert_eq!(assign(&mut settings, "perfil", "ctrl-u".into()), Some("Expandir ou recolher pessoas"));
        assert_eq!(keys("perfil"), "ctrl-u");
        // "pessoas" lost Ctrl+U, which was its default: it is left without keys.
        assert_eq!(keys("pessoas"), "");
        assert_eq!(action("u", true, false, false), Some("perfil"));
        assert_eq!(assign(&mut settings, "perfil", "ctrl-p".into()), None);
        assert!(!settings.shortcuts.contains_key("perfil"));
    }
}
