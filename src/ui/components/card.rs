use crate::theme::{self, CARD_RADIUS, fonts};
use eframe::egui::{Frame, InnerResponse, Margin, Stroke, Ui};

/// A card: card background, 1 px border, radius 12, 24 px padding.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let t = theme::current(ui.ctx());
    Frame::new()
        .fill(t.card)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::same(24))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
}

/// Title (semibold 18) + muted description, as in shadcn `CardHeader`.
pub fn card_header(ui: &mut Ui, title: &str, description: &str) {
    let t = theme::current(ui.ctx());
    ui.spacing_mut().item_spacing.y = 4.0;
    super::text(ui, title, 18.0, fonts::Weight::SemiBold, t.fg);
    if !description.is_empty() {
        super::text(ui, description, 14.0, fonts::Weight::Regular, t.muted_fg);
    }
    ui.spacing_mut().item_spacing.y = 8.0;
    ui.add_space(16.0);
}
