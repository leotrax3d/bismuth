//! Bismuth component library (shadcn/ui style, painted by hand on top of egui).

pub mod badge;
pub mod button;
pub mod card;
pub mod command_palette;
pub mod dialog;
pub mod hotkey_field;
pub mod input;
pub mod scroll_area;
pub mod select;
pub mod slider;
pub mod switch;
pub mod tabs;
pub mod toast;
pub mod tooltip;

pub use badge::{Badge, BadgeVariant};
pub use button::{Button, ButtonSize, ButtonVariant};
pub use card::{card, card_header};
pub use command_palette::{CommandItem, CommandPalette};
pub use dialog::Dialog;
pub use hotkey_field::HotkeyField;
pub use input::Input;
pub use scroll_area::scroll_area;
pub use select::Select;
pub use slider::Slider;
pub use switch::Switch;
pub use tabs::Tabs;
pub use toast::{ToastKind, toast};
pub use tooltip::tooltip;

use crate::theme::{self, Theme, fonts};
use eframe::egui::{self, Align2, Color32, Rect, Response, Stroke, StrokeKind, Ui};

/// Focus ring: 2 px ring color, offset by 2 px (shadcn `ring-2 ring-offset-2`).
pub(crate) fn focus_ring(ui: &Ui, resp: &Response, radius: u8) {
    if resp.has_focus() {
        let t = theme::current(ui.ctx());
        ui.painter().rect_stroke(
            resp.rect.expand(2.0),
            radius + 2,
            Stroke::new(2.0, t.ring.gamma_multiply(0.6)),
            StrokeKind::Outside,
        );
    }
}

/// Paint a Lucide icon centered in `rect`.
pub fn paint_icon(ui: &Ui, rect: Rect, icon: &str, size: f32, color: Color32) {
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, fonts::icon_font(size), color);
}

/// A standalone icon.
pub fn icon(ui: &mut Ui, icon: &str, size: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    paint_icon(ui, rect, icon, size, color);
    resp
}

/// Text with explicit size/weight/color.
pub fn text(ui: &mut Ui, s: &str, size: f32, weight: fonts::Weight, color: Color32) -> Response {
    ui.label(egui::RichText::new(s).font(fonts::font(size, weight)).color(color))
}

pub fn muted(ui: &mut Ui, s: &str) -> Response {
    let t: Theme = theme::current(ui.ctx());
    text(ui, s, 14.0, fonts::Weight::Regular, t.muted_fg)
}

/// Right-aligned button row of a dialog. One row high: a plain right-to-left layout
/// would take all remaining height and stretch the dialog to the window size.
pub fn footer<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 36.0),
        egui::Layout::right_to_left(egui::Align::Center),
        add,
    )
    .inner
}

/// A 1 px horizontal separator in the border color.
pub fn separator(ui: &mut Ui) {
    let t = theme::current(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0, t.border);
}
