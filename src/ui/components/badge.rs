use crate::theme::{self, fonts};
use eframe::egui::{Response, Sense, Stroke, StrokeKind, Ui, Vec2, Widget};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BadgeVariant {
    #[default]
    Default,
    Secondary,
    Outline,
    Destructive,
    Success,
}

pub struct Badge<'a> {
    text: &'a str,
    variant: BadgeVariant,
}

impl<'a> Badge<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text, variant: BadgeVariant::Default }
    }
    pub fn variant(mut self, v: BadgeVariant) -> Self {
        self.variant = v;
        self
    }
}

impl Widget for Badge<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = theme::current(ui.ctx());
        let (fg, bg, border) = match self.variant {
            BadgeVariant::Default => (t.primary_fg, t.primary, None),
            BadgeVariant::Secondary => (t.fg, t.secondary, None),
            BadgeVariant::Outline => (t.fg, t.bg, Some(t.border)),
            BadgeVariant::Destructive => (t.destructive_fg, t.destructive, None),
            BadgeVariant::Success => (t.success, t.success.gamma_multiply(0.15), Some(t.success.gamma_multiply(0.4))),
        };
        let g = ui.painter().layout_no_wrap(self.text.to_owned(), fonts::font(12.0, fonts::Weight::SemiBold), fg);
        let size = Vec2::new(g.size().x + 20.0, 22.0);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter().rect(rect, 6, bg, border.map_or(Stroke::NONE, |c| Stroke::new(1.0, c)), StrokeKind::Inside);
        ui.painter().galley(rect.center() - g.size() / 2.0, g, fg);
        resp
    }
}
