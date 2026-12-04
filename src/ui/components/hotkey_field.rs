//! Hotkey field with recording: click it, press the combination, done.
//!
//! While recording, the field holds keyboard focus and takes every key event, so
//! the app's own shortcuts do not fire. Esc without modifiers cancels.
//! The result uses the spelling `actions::hotkey::parse` understands (`Ctrl+Shift+M`).

use super::{paint_icon, tooltip};
use crate::i18n::tr;
use crate::theme::{self, RADIUS, fonts, icons};
use eframe::egui::{self, Event, Key, Modifiers, Response, Sense, Stroke, StrokeKind, Ui, Vec2, Widget};

pub struct HotkeyField<'a> {
    value: &'a mut String,
    width: f32,
    id_salt: &'a str,
}

impl<'a> HotkeyField<'a> {
    pub fn new(value: &'a mut String, id_salt: &'a str) -> Self {
        Self { value, width: 200.0, id_salt }
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
}

fn flag() -> egui::Id {
    egui::Id::unique("hotkey-recording")
}

/// Whether some hotkey field is recording (global shortcuts should stay quiet).
pub fn recording(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(flag()).unwrap_or(false))
}

/// Name of `key` as the hotkey parser spells it.
fn key_name(key: Key) -> Option<String> {
    Some(
        match key {
            Key::ArrowUp => "Up",
            Key::ArrowDown => "Down",
            Key::ArrowLeft => "Left",
            Key::ArrowRight => "Right",
            Key::Escape => "Esc",
            Key::Enter => "Enter",
            Key::Tab => "Tab",
            Key::Space => "Space",
            Key::Backspace => "Backspace",
            Key::Delete => "Delete",
            Key::Insert => "Insert",
            Key::Home => "Home",
            Key::End => "End",
            Key::PageUp => "PageUp",
            Key::PageDown => "PageDown",
            // Punctuation as the plain ASCII character (egui shows some as typographic symbols).
            Key::Minus => "-",
            Key::Plus | Key::Equals => "=",
            Key::Comma => ",",
            Key::Period => ".",
            Key::Semicolon => ";",
            Key::Slash => "/",
            Key::Backslash => "\\",
            Key::Backtick => "`",
            Key::OpenBracket => "[",
            Key::CloseBracket => "]",
            Key::Quote => "'",
            _ => {
                let s = key.symbol_or_name();
                // Letters, digits, punctuation, F1–F24.
                return (s.chars().count() == 1 || (s.starts_with('F') && s[1..].parse::<u8>().is_ok()))
                    .then(|| s.to_uppercase());
            }
        }
        .to_owned(),
    )
}

/// `Ctrl+Shift+M` from modifiers and a key.
pub fn combo(mods: Modifiers, key: Key) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if mods.ctrl || (mods.command && !mods.mac_cmd) {
        parts.push("Ctrl".into());
    }
    if mods.alt {
        parts.push("Alt".into());
    }
    if mods.shift {
        parts.push("Shift".into());
    }
    if mods.mac_cmd {
        parts.push("Win".into());
    }
    parts.push(key_name(key)?);
    Some(parts.join("+"))
}

impl Widget for HotkeyField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = theme::current(ui.ctx());
        let id = ui.make_persistent_id(self.id_salt);
        let mut rec = ui.data(|d| d.get_temp::<bool>(id).unwrap_or(false));
        let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(self.width, 36.0), Sense::click());
        if resp.clicked() {
            rec = !rec;
        }
        if rec {
            resp.request_focus();
            // Take the keys before anything else sees them.
            let mut got: Option<Option<String>> = None;
            ui.input_mut(|i| {
                i.events.retain(|e| match e {
                    Event::Key { key, pressed, modifiers, .. } => {
                        if *pressed && got.is_none() {
                            got = Some(if *key == Key::Escape && modifiers.is_none() { None } else { combo(*modifiers, *key) });
                        }
                        false
                    }
                    Event::Text(_) => false,
                    _ => true,
                });
            });
            match got {
                Some(Some(c)) => {
                    *self.value = c;
                    resp.mark_changed();
                    rec = false;
                }
                Some(None) => rec = false, // Esc: cancel
                None => {}
            }
            if resp.clicked_elsewhere() {
                rec = false;
            }
            ui.ctx().request_repaint();
        }
        ui.data_mut(|d| d.insert_temp(id, rec));
        // Shared flag for the global shortcuts (last field drawn wins; one records at a time).
        if rec || resp.has_focus() {
            ui.ctx().data_mut(|d| d.insert_temp(flag(), rec));
        }
        if !rec {
            resp.surrender_focus();
        }

        // Paint: like an input; recording shows a pulsing ring and a hint.
        let hover = theme::anim(ui.ctx(), id.with("h"), resp.hovered());
        let p = ui.painter();
        p.rect_filled(rect, RADIUS, t.bg);
        let ring = if rec {
            let pulse = (ui.input(|i| i.time) * 4.0).sin() as f32 * 0.5 + 0.5;
            Stroke::new(2.0, t.ring.gamma_multiply(0.5 + 0.5 * pulse))
        } else {
            Stroke::new(1.0, theme::lerp(t.border, t.ring, hover * 0.5))
        };
        p.rect_stroke(rect, RADIUS, ring, StrokeKind::Inside);
        let icon_r = egui::Rect::from_center_size(egui::pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(15.0));
        paint_icon(ui, icon_r, if rec { icons::CIRCLE_DOT } else { icons::KEYBOARD }, 15.0, if rec { t.destructive } else { t.muted_fg });
        let (label, color) = if rec {
            (tr("hotkey.recording").to_owned(), t.muted_fg)
        } else if self.value.trim().is_empty() {
            (tr("hotkey.record").to_owned(), t.muted_fg)
        } else {
            (self.value.clone(), t.fg)
        };
        let galley_pos = egui::pos2(rect.left() + 34.0, rect.center().y);
        ui.painter().with_clip_rect(rect.shrink(2.0)).text(
            galley_pos,
            egui::Align2::LEFT_CENTER,
            label,
            fonts::font(14.0, fonts::Weight::Regular),
            color,
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        tooltip(resp, tr("hotkey.hint"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combos_parse_back() {
        let m = Modifiers { ctrl: true, shift: true, ..Default::default() };
        assert_eq!(combo(m, Key::M).as_deref(), Some("Ctrl+Shift+M"));
        assert_eq!(combo(Modifiers { alt: true, ..Default::default() }, Key::F4).as_deref(), Some("Alt+F4"));
        assert_eq!(combo(Modifiers::NONE, Key::ArrowUp).as_deref(), Some("Up"));
        for s in ["Ctrl+Shift+M", "Alt+F4", "Up", "Ctrl+-"] {
            assert!(crate::actions::hotkey::parse(s).is_ok(), "{s}");
        }
        assert_eq!(combo(Modifiers { ctrl: true, ..Default::default() }, Key::Minus).as_deref(), Some("Ctrl+-"));
    }
}
