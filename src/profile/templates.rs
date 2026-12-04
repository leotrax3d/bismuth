//! Built-in profile templates (Streaming, video call, coding, media).
//!
//! Templates are laid out row by row and cut to the deck's size, so they work on
//! every model (a smaller deck simply gets the first keys of each row).

use super::{KeyConfig, Profile};
use crate::i18n::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Template {
    Streaming,
    Call,
    Coding,
    Media,
    Gaming,
    Office,
    Music,
}

impl Template {
    pub const ALL: [Template; 7] = [
        Template::Streaming,
        Template::Call,
        Template::Coding,
        Template::Media,
        Template::Gaming,
        Template::Office,
        Template::Music,
    ];

    pub fn name(self) -> &'static str {
        tr(match self {
            Template::Streaming => "template.streaming",
            Template::Call => "template.call",
            Template::Coding => "template.coding",
            Template::Media => "template.media",
            Template::Gaming => "template.gaming",
            Template::Office => "template.office",
            Template::Music => "template.music",
        })
    }
}

/// One key of a template: action, parameter, title, chart width (0 = no chart).
type K = (&'static str, &'static str, &'static str, u8);

fn rows(t: Template) -> Vec<Vec<K>> {
    match t {
        Template::Streaming => vec![
            vec![
                ("sys.hotkey", "Ctrl+Shift+1", "tpl.scene1", 0),
                ("sys.hotkey", "Ctrl+Shift+2", "tpl.scene2", 0),
                ("sys.hotkey", "Ctrl+Shift+3", "tpl.scene3", 0),
                ("sys.hotkey", "Ctrl+Shift+R", "REC", 0),
                ("sys.hotkey", "Ctrl+Shift+S", "LIVE", 0),
                ("sys.screenshot", "", "", 0),
                ("live.clock", "", "", 0),
                ("live.stopwatch", "", "", 0),
            ],
            vec![
                ("media.mic_mute", "", "", 0),
                ("media.mute", "", "", 0),
                ("audio.app_down", "Discord", "Discord", 0),
                ("audio.app_up", "Discord", "Discord", 0),
                ("sound.stop", "", "", 0),
            ],
            vec![("live.cpu", "", "CPU", 3), ("", "", "", 0), ("", "", "", 0), ("live.net_up", "", "", 2)],
        ],
        Template::Call => vec![
            vec![
                ("media.mic_mute", "", "", 0),
                ("live.camera", "", "", 0),
                ("sys.hotkey", "Ctrl+Shift+K", "✋", 0),
                ("sys.hotkey", "Ctrl+Shift+E", "tpl.share", 0),
                ("sys.hotkey", "Ctrl+Shift+H", "tpl.end", 0),
            ],
            vec![
                ("media.vol_down", "", "", 0),
                ("media.mute", "", "", 0),
                ("media.vol_up", "", "", 0),
                ("live.countdown", "25:00", "", 0),
                ("live.clock", "", "", 0),
            ],
            vec![("sys.lock", "", "", 0), ("live.cpu", "", "CPU", 2)],
        ],
        Template::Coding => vec![
            vec![
                ("sys.hotkey", "Ctrl+Shift+P", "⌘ P", 0),
                ("sys.hotkey", "Ctrl+`", "Term", 0),
                ("sys.hotkey", "F5", "tpl.run", 0),
                ("sys.hotkey", "Shift+F5", "tpl.stop", 0),
                ("sys.hotkey", "Ctrl+S", "tpl.save", 0),
            ],
            vec![
                ("sys.open_url", "https://github.com", "GitHub", 0),
                ("sys.hotkey", "Ctrl+Shift+F", "tpl.find", 0),
                ("sys.hotkey", "Ctrl+/", "//", 0),
                ("live.countdown", "25:00", "tpl.focus", 0),
                ("live.clock", "", "", 0),
            ],
            vec![("live.cpu", "", "CPU", 3), ("", "", "", 0), ("", "", "", 0), ("live.ram", "", "RAM", 2)],
        ],
        Template::Media => vec![
            vec![
                ("media.prev", "", "", 0),
                ("media.play_pause", "", "", 0),
                ("media.next", "", "", 0),
                ("media.stop", "", "", 0),
                ("live.clock", "", "", 0),
            ],
            vec![
                ("media.vol_down", "", "", 0),
                ("media.mute", "", "", 0),
                ("media.vol_up", "", "", 0),
                ("audio.app_down", "Spotify", "Spotify", 0),
                ("audio.app_up", "Spotify", "Spotify", 0),
            ],
            vec![("live.net_down", "", "", 3), ("", "", "", 0), ("", "", "", 0), ("audio.app_mute", "Spotify", "", 0)],
        ],
        Template::Gaming => vec![
            vec![
                ("media.mic_mute", "", "", 0),
                ("audio.app_mute", "Discord", "Discord", 0),
                ("audio.app_down", "Discord", "Discord", 0),
                ("audio.app_up", "Discord", "Discord", 0),
                ("sys.hotkey", "Alt+F10", "tpl.clip", 0),
            ],
            vec![
                ("media.play_pause", "", "", 0),
                ("media.next", "", "", 0),
                ("media.vol_down", "", "", 0),
                ("media.vol_up", "", "", 0),
                ("sys.screenshot", "", "", 0),
            ],
            vec![("live.cpu", "", "CPU", 2), ("", "", "", 0), ("live.ram", "", "RAM", 2), ("", "", "", 0), ("live.clock", "", "", 0)],
        ],
        Template::Office => vec![
            vec![
                ("sys.hotkey", "Ctrl+C", "tpl.copy", 0),
                ("sys.hotkey", "Ctrl+V", "tpl.paste", 0),
                ("sys.hotkey", "Ctrl+Z", "tpl.undo", 0),
                ("sys.hotkey", "Ctrl+Y", "tpl.redo", 0),
                ("sys.hotkey", "Ctrl+S", "tpl.save", 0),
            ],
            vec![
                ("sys.hotkey", "Win+D", "tpl.desktop", 0),
                ("sys.hotkey", "Win+E", "tpl.explorer", 0),
                ("win.minimize", "", "", 0),
                ("win.maximize", "", "", 0),
                ("sys.screenshot", "", "", 0),
            ],
            vec![
                ("live.countdown", "25:00", "tpl.focus", 0),
                ("live.date", "", "", 0),
                ("live.clock", "", "", 0),
                ("media.mic_mute", "", "", 0),
                ("sys.lock", "", "", 0),
            ],
        ],
        Template::Music => vec![
            vec![
                ("sys.hotkey", "Space", "tpl.play", 0),
                ("sys.hotkey", "R", "REC", 0),
                ("sys.hotkey", "Home", "tpl.start", 0),
                ("sys.hotkey", "L", "Loop", 0),
                ("sys.hotkey", "C", "tpl.metronome", 0),
            ],
            vec![
                ("sys.hotkey", "Ctrl+Z", "tpl.undo", 0),
                ("sys.hotkey", "Ctrl+S", "tpl.save", 0),
                ("media.vol_down", "", "", 0),
                ("media.mute", "", "", 0),
                ("media.vol_up", "", "", 0),
            ],
            vec![("live.cpu", "", "CPU", 3), ("", "", "", 0), ("", "", "", 0), ("live.stopwatch", "", "", 0), ("live.clock", "", "", 0)],
        ],
    }
}

/// A new profile from `t` for a deck with `rows`×`cols` keys.
pub fn build(t: Template, rows_n: usize, cols: usize) -> Profile {
    let mut p = Profile::new(t.name(), rows_n * cols);
    for (r, row) in rows(t).into_iter().take(rows_n).enumerate() {
        for (c, &(action, param, title, span)) in row.iter().take(cols).enumerate() {
            if action.is_empty() || crate::actions::find(action).is_none() {
                continue;
            }
            let mut k = KeyConfig::for_action(action);
            k.param = param.to_owned();
            // `tpl.*` titles are translated, the rest (names, symbols) stay as they are.
            k.title = if title.starts_with("tpl.") { tr(title).to_owned() } else { title.to_owned() };
            if span > 0 {
                k.chart = true;
                k.span = span.min((cols - c) as u8);
            }
            if let Some(slot) = p.key_mut(0, r * cols + c) {
                *slot = Some(k);
            }
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_fit_every_size() {
        for t in Template::ALL {
            for (r, c) in [(3, 5), (4, 8), (2, 4)] {
                let p = build(t, r, c);
                assert_eq!(p.pages[0].keys.len(), r * c);
                assert!(p.pages[0].keys.iter().flatten().count() >= r.min(2) * 2, "{t:?} {r}x{c}");
                for k in p.pages[0].keys.iter().flatten() {
                    assert!(crate::actions::find(&k.action).is_some(), "{}", k.action);
                }
            }
        }
    }
}
