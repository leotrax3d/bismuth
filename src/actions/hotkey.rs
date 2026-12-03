//! Hotkey strings like `Ctrl+Shift+M` or `Alt+F4`, parsed independently of the input backend.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    Ctrl,
    Shift,
    Alt,
    Meta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    Enter,
    Tab,
    Escape,
    Space,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    PrintScreen,
    F(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPart {
    Char(char),
    Named(Named),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotkey {
    pub modifiers: Vec<Modifier>,
    pub key: Option<KeyPart>,
}

pub fn parse(s: &str) -> Result<Hotkey, String> {
    let mut modifiers = Vec::new();
    let mut key = None;
    let parts: Vec<&str> = s.split('+').map(str::trim).collect();
    for (i, raw) in parts.iter().enumerate() {
        // "Ctrl++" means the plus key.
        let part = if raw.is_empty() && i == parts.len() - 1 && s.trim_end().ends_with("++") {
            "+"
        } else {
            raw
        };
        if part.is_empty() {
            continue;
        }
        let low = part.to_lowercase();
        let m = match low.as_str() {
            "ctrl" | "control" | "strg" => Some(Modifier::Ctrl),
            "shift" | "umschalt" => Some(Modifier::Shift),
            "alt" | "option" => Some(Modifier::Alt),
            "win" | "super" | "meta" | "cmd" | "windows" => Some(Modifier::Meta),
            _ => None,
        };
        if let Some(m) = m {
            if !modifiers.contains(&m) {
                modifiers.push(m);
            }
            continue;
        }
        if key.is_some() {
            return Err(format!("more than one key: {part}"));
        }
        let named = match low.as_str() {
            "enter" | "return" => Some(Named::Enter),
            "tab" => Some(Named::Tab),
            "esc" | "escape" => Some(Named::Escape),
            "space" | "leertaste" => Some(Named::Space),
            "backspace" => Some(Named::Backspace),
            "del" | "delete" | "entf" => Some(Named::Delete),
            "ins" | "insert" | "einfg" => Some(Named::Insert),
            "home" | "pos1" => Some(Named::Home),
            "end" | "ende" => Some(Named::End),
            "pageup" | "pgup" | "bildauf" => Some(Named::PageUp),
            "pagedown" | "pgdn" | "bildab" => Some(Named::PageDown),
            "up" => Some(Named::Up),
            "down" => Some(Named::Down),
            "left" => Some(Named::Left),
            "right" => Some(Named::Right),
            "print" | "printscreen" | "druck" => Some(Named::PrintScreen),
            f if f.len() >= 2 && f.starts_with('f') => f[1..]
                .parse::<u8>()
                .ok()
                .filter(|n| (1..=24).contains(n))
                .map(Named::F),
            _ => None,
        };
        key = Some(match named {
            Some(n) => KeyPart::Named(n),
            None => {
                let mut cs = part.chars();
                match (cs.next(), cs.next()) {
                    (Some(c), None) => KeyPart::Char(c.to_lowercase().next().unwrap_or(c)),
                    _ => return Err(format!("unknown key: {part}")),
                }
            }
        });
    }
    if modifiers.is_empty() && key.is_none() {
        return Err("empty hotkey".into());
    }
    Ok(Hotkey { modifiers, key })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_forms() {
        let h = parse("Ctrl+Shift+M").unwrap();
        assert_eq!(h.modifiers, [Modifier::Ctrl, Modifier::Shift]);
        assert_eq!(h.key, Some(KeyPart::Char('m')));
        assert_eq!(
            parse("alt + f4").unwrap().key,
            Some(KeyPart::Named(Named::F(4)))
        );
        assert_eq!(
            parse("Strg+Entf").unwrap(),
            Hotkey {
                modifiers: vec![Modifier::Ctrl],
                key: Some(KeyPart::Named(Named::Delete))
            }
        );
        assert_eq!(parse("Ctrl++").unwrap().key, Some(KeyPart::Char('+')));
        assert_eq!(parse("Win").unwrap().key, None);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse("").is_err());
        assert!(parse("Ctrl+A+B").is_err());
        assert!(parse("Ctrl+Banana").is_err());
        assert!(parse("F99").is_err());
    }
}
