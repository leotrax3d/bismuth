//! Command palette (Ctrl+K): filterable list with keyboard navigation.

use super::{Input, paint_icon};
use crate::i18n::tr;
use crate::theme::{self, CARD_RADIUS, RADIUS, fonts, icons};
use eframe::egui::{self, Area, Frame, Id, Margin, Order, Sense, Stroke, Vec2};

#[derive(Debug, Clone)]
pub struct CommandItem {
    pub id: &'static str,
    pub label: String,
    pub icon: &'static str,
    pub shortcut: Option<&'static str>,
}

#[derive(Debug, Default)]
pub struct CommandPalette {
    pub open: bool,
    query: String,
    selected: usize,
    just_opened: bool,
}

/// Case-insensitive subsequence match ("tgth" matches "Toggle theme").
pub fn fuzzy_match(query: &str, text: &str) -> bool {
    let text = text.to_lowercase();
    let mut chars = text.chars();
    query.to_lowercase().chars().filter(|c| !c.is_whitespace()).all(|q| chars.any(|c| c == q))
}

impl CommandPalette {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if self.open {
            self.query.clear();
            self.selected = 0;
            self.just_opened = true;
        }
    }

    /// Show the palette; returns the id of the chosen command.
    pub fn show(&mut self, ctx: &egui::Context, items: &[CommandItem]) -> Option<&'static str> {
        let t = theme::current(ctx);
        let id = Id::unique("bismuth.palette");
        let k = theme::anim(ctx, id.with("anim"), self.open);
        if k <= 0.0 {
            return None;
        }
        let screen = ctx.content_rect();
        let overlay = Area::new(id.with("overlay")).order(Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(r, 0, t.overlay.gamma_multiply(k * 0.7));
            resp
        });
        if overlay.inner.clicked() {
            self.open = false;
        }
        let filtered: Vec<&CommandItem> = items.iter().filter(|i| fuzzy_match(&self.query, &i.label)).collect();
        if self.open {
            ctx.input(|i| {
                if i.key_pressed(egui::Key::Escape) {
                    self.open = false;
                }
                if i.key_pressed(egui::Key::ArrowDown) && !filtered.is_empty() {
                    self.selected = (self.selected + 1) % filtered.len();
                }
                if i.key_pressed(egui::Key::ArrowUp) && !filtered.is_empty() {
                    self.selected = (self.selected + filtered.len() - 1) % filtered.len();
                }
            });
        }
        self.selected = self.selected.min(filtered.len().saturating_sub(1));
        let mut chosen = None;
        let width = 560.0;
        Area::new(id.with("panel"))
            .order(Order::Foreground)
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(egui::pos2(screen.center().x, screen.top() + screen.height() * 0.18 - (1.0 - k) * 8.0))
            .show(ctx, |ui| {
                ui.multiply_opacity(k);
                Frame::new()
                    .fill(t.popover)
                    .stroke(Stroke::new(1.0, t.border))
                    .corner_radius(CARD_RADIUS)
                    .inner_margin(Margin::same(8))
                    .shadow(ui.visuals().window_shadow)
                    .show(ui, |ui| {
                        ui.set_width(width);
                        let before = self.query.clone();
                        let resp = ui.add(Input::new(&mut self.query).placeholder(tr("palette.placeholder")).icon(icons::SEARCH).id_salt("palette.query"));
                        if self.just_opened {
                            resp.request_focus();
                            self.just_opened = false;
                        }
                        if before != self.query {
                            self.selected = 0;
                        }
                        if self.open && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            chosen = filtered.get(self.selected).map(|c| c.id);
                        }
                        super::separator(ui);
                        super::text(ui, tr("palette.group.general"), 12.0, fonts::Weight::Medium, t.muted_fg);
                        if filtered.is_empty() {
                            ui.add_space(16.0);
                            ui.vertical_centered(|ui| super::muted(ui, tr("palette.empty")));
                            ui.add_space(16.0);
                        }
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (i, item) in filtered.iter().enumerate() {
                            let (r, row) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::click());
                            if row.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
                                self.selected = i;
                            }
                            if i == self.selected {
                                ui.painter().rect_filled(r, RADIUS - 2, t.accent);
                            }
                            let ir = egui::Rect::from_center_size(egui::pos2(r.left() + 18.0, r.center().y), Vec2::splat(16.0));
                            paint_icon(ui, ir, item.icon, 16.0, t.muted_fg);
                            ui.painter().text(egui::pos2(r.left() + 36.0, r.center().y), egui::Align2::LEFT_CENTER, &item.label, fonts::font(14.0, fonts::Weight::Regular), t.fg);
                            if let Some(s) = item.shortcut {
                                ui.painter().text(egui::pos2(r.right() - 10.0, r.center().y), egui::Align2::RIGHT_CENTER, s, fonts::font(12.0, fonts::Weight::Regular), t.muted_fg);
                            }
                            if row.clicked() {
                                chosen = Some(item.id);
                            }
                        }
                    });
            });
        if chosen.is_some() {
            self.open = false;
        }
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::fuzzy_match;

    #[test]
    fn fuzzy() {
        assert!(fuzzy_match("", "anything"));
        assert!(fuzzy_match("tgth", "Toggle theme"));
        assert!(fuzzy_match("THEME", "toggle theme"));
        assert!(!fuzzy_match("xyz", "toggle theme"));
    }
}
