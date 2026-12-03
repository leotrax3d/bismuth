use crate::theme::{self, fonts};
use eframe::egui::{RichText, Response};

/// Attach a tooltip to any response.
pub fn tooltip(resp: Response, text: &str) -> Response {
    let t = theme::current(&resp.ctx);
    resp.on_hover_ui(|ui| {
        ui.label(RichText::new(text).font(fonts::font(12.0, fonts::Weight::Medium)).color(t.fg));
    })
}
