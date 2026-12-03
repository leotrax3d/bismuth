use super::{Button, ButtonSize, ButtonVariant, card_header};
use crate::theme::{self, CARD_RADIUS, icons};
use eframe::egui::{self, Area, Frame, Id, LayerId, Margin, Order, Sense, Stroke, Ui, Vec2};

/// Modal dialog with dimmed overlay. Closes on Esc, the × button or a click outside.
pub struct Dialog<'a> {
    id: Id,
    title: &'a str,
    description: &'a str,
    width: f32,
}

impl<'a> Dialog<'a> {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, title: &'a str) -> Self {
        Self { id: Id::unique(id_salt), title, description: "", width: 440.0 }
    }
    pub fn description(mut self, d: &'a str) -> Self {
        self.description = d;
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }

    /// Show while `*open` is true (fades out after it turns false).
    pub fn show<R>(self, ctx: &egui::Context, open: &mut bool, add: impl FnOnce(&mut Ui, &mut bool) -> R) -> Option<R> {
        let t = theme::current(ctx);
        let k = theme::anim(ctx, self.id.with("anim"), *open);
        if k <= 0.0 {
            return None;
        }
        let screen = ctx.content_rect();
        // Overlay: blocks interaction below and closes on click.
        let overlay = Area::new(self.id.with("overlay"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(r, 0, t.overlay.gamma_multiply(k));
                resp
            });
        if *open && (overlay.inner.clicked() || ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
            *open = false;
        }
        let layer = LayerId::new(Order::Foreground, self.id.with("dialog"));
        let result = Area::new(self.id.with("dialog"))
            .order(Order::Foreground)
            .pivot(egui::Align2::CENTER_CENTER)
            .fixed_pos(screen.center() + Vec2::new(0.0, (1.0 - k) * 8.0))
            .show(ctx, |ui| {
                ui.multiply_opacity(k);
                Frame::new()
                    .fill(t.bg)
                    .stroke(Stroke::new(1.0, t.border))
                    .corner_radius(CARD_RADIUS)
                    .inner_margin(Margin::same(24))
                    .shadow(ui.visuals().window_shadow)
                    .show(ui, |ui| {
                        ui.set_width(self.width);
                        let top_right = ui.max_rect().right_top();
                        card_header(ui, self.title, self.description);
                        let close = ui.put(
                            egui::Rect::from_min_size(top_right + Vec2::new(-28.0, -8.0), Vec2::splat(28.0)),
                            Button::icon_only(icons::X).variant(ButtonVariant::Ghost).size(ButtonSize::Icon),
                        );
                        if close.clicked() {
                            *open = false;
                        }
                        add(ui, open)
                    })
                    .inner
            })
            .inner;
        ctx.move_to_top(layer);
        Some(result)
    }
}
