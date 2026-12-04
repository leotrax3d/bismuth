use super::{focus_ring, paint_icon};
use crate::theme::{self, RADIUS, fonts, icons};
use eframe::egui::{self, Area, Frame, Id, Margin, Order, Response, Sense, Stroke, StrokeKind, Ui, Vec2, Widget};

/// Dropdown select. `selected` is an index into `options`.
pub struct Select<'a> {
    id: Id,
    selected: &'a mut usize,
    options: &'a [&'a str],
    width: f32,
}

impl<'a> Select<'a> {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, selected: &'a mut usize, options: &'a [&'a str]) -> Self {
        Self { id: Id::unique(id_salt), selected, options, width: 200.0 }
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
}

impl Widget for Select<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = theme::current(ui.ctx());
        let id = ui.make_persistent_id(self.id);
        let mut open = ui.data(|d| d.get_temp::<bool>(id).unwrap_or(false));
        let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(self.width, 36.0), Sense::click());
        let hover = theme::anim(ui.ctx(), id.with("h"), resp.hovered() || open);
        ui.painter().rect(rect, RADIUS, theme::lerp(t.bg, t.accent, hover * 0.5), Stroke::new(1.0, t.input), StrokeKind::Inside);
        let label = self.options.get(*self.selected).copied().unwrap_or(crate::i18n::tr("select.placeholder"));
        let g = ui.painter().layout_no_wrap(label.to_owned(), fonts::font(14.0, fonts::Weight::Regular), t.fg);
        ui.painter().galley(egui::pos2(rect.left() + 12.0, rect.center().y - g.size().y / 2.0), g, t.fg);
        let chevron = egui::Rect::from_center_size(egui::pos2(rect.right() - 20.0, rect.center().y), Vec2::splat(16.0));
        paint_icon(ui, chevron, icons::CHEVRON_DOWN, 16.0, t.muted_fg);
        focus_ring(ui, &resp, RADIUS);

        if resp.clicked() {
            open = !open;
        }
        if resp.has_focus() && !open && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)) {
            open = true;
        }

        let t_open = theme::anim(ui.ctx(), id.with("open"), open);
        if t_open > 0.0 {
            // Stay inside the window: long lists scroll; open upwards if there is more room above.
            let screen = ui.ctx().content_rect();
            let full = self.options.len() as f32 * 32.0 + 8.0;
            let below = screen.bottom() - rect.bottom() - 12.0;
            let above = rect.top() - screen.top() - 12.0;
            let up = below < full.min(240.0) && above > below;
            let max_h = (if up { above } else { below }).clamp(96.0, 360.0);
            let h = full.min(max_h);
            let pos = if up {
                rect.left_top() - Vec2::new(0.0, h + 4.0)
            } else {
                rect.left_bottom() + Vec2::new(0.0, 4.0 + (1.0 - t_open) * -4.0)
            };
            let area = Area::new(id.with("popup"))
                .order(Order::Tooltip) // above dialogs, which move themselves to the top
                .fixed_pos(pos)
                .show(ui.ctx(), |ui| {
                    ui.multiply_opacity(t_open);
                    Frame::new()
                        .fill(t.popover)
                        .stroke(Stroke::new(1.0, t.border))
                        .corner_radius(RADIUS)
                        .inner_margin(Margin::same(4))
                        .shadow(ui.visuals().popup_shadow)
                        .show(ui, |ui| {
                            ui.set_width(self.width - 8.0);
                            egui::ScrollArea::vertical().max_height(h - 8.0).show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for (i, opt) in self.options.iter().enumerate() {
                                let (r, row) = ui.allocate_exact_size(Vec2::new(self.width - 8.0, 32.0), Sense::click());
                                if row.hovered() {
                                    ui.painter().rect_filled(r, 6, t.accent);
                                }
                                let g = ui.painter().layout_no_wrap((*opt).to_owned(), fonts::font(14.0, fonts::Weight::Regular), t.fg);
                                ui.painter().galley(egui::pos2(r.left() + 8.0, r.center().y - g.size().y / 2.0), g, t.fg);
                                if i == *self.selected {
                                    let c = egui::Rect::from_center_size(egui::pos2(r.right() - 16.0, r.center().y), Vec2::splat(16.0));
                                    paint_icon(ui, c, icons::CHECK, 16.0, t.fg);
                                }
                                if row.clicked() && open {
                                    *self.selected = i;
                                    open = false;
                                    resp.mark_changed();
                                }
                            }
                            });
                        });
                });
            if open {
                let clicked_outside = ui.input(|i| i.pointer.any_click())
                    && !resp.clicked()
                    && !ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| area.response.rect.contains(p));
                if clicked_outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    open = false;
                }
            }
        }
        ui.data_mut(|d| d.insert_temp(id, open));
        resp
    }
}
