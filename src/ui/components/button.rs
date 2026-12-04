use super::{focus_ring, paint_icon};
use crate::theme::{self, RADIUS, fonts};
use eframe::egui::{self, Color32, Response, Sense, Stroke, StrokeKind, Ui, Vec2, Widget};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    #[default]
    Default,
    Secondary,
    Outline,
    Ghost,
    Destructive,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonSize {
    Sm,
    #[default]
    Md,
    Lg,
    /// Square icon-only button.
    Icon,
}

#[must_use]
pub struct Button<'a> {
    text: Option<&'a str>,
    icon: Option<&'static str>,
    variant: ButtonVariant,
    size: ButtonSize,
    enabled: bool,
    min_width: f32,
    active: bool,
    left: bool,
}

impl<'a> Button<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text: Some(text), icon: None, variant: ButtonVariant::Default, size: ButtonSize::Md, enabled: true, min_width: 0.0, active: false, left: false }
    }
    pub fn icon_only(icon: &'static str) -> Self {
        Self { text: None, icon: Some(icon), variant: ButtonVariant::Ghost, size: ButtonSize::Icon, enabled: true, min_width: 0.0, active: false, left: false }
    }
    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn variant(mut self, v: ButtonVariant) -> Self {
        self.variant = v;
        self
    }
    pub fn size(mut self, s: ButtonSize) -> Self {
        self.size = s;
        self
    }
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }
    pub fn min_width(mut self, w: f32) -> Self {
        self.min_width = w;
        self
    }
    /// Align icon and text to the left edge (menu items).
    pub fn left(mut self) -> Self {
        self.left = true;
        self
    }
    /// Highlight as the active selection (bismuth shimmer outline).
    pub fn active(mut self, a: bool) -> Self {
        self.active = a;
        self
    }
}

impl Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = theme::current(ui.ctx());
        let (height, pad_x, font_size) = match self.size {
            ButtonSize::Sm => (32.0, 12.0, 13.0),
            ButtonSize::Md => (36.0, 16.0, 14.0),
            ButtonSize::Lg => (40.0, 32.0, 14.0),
            ButtonSize::Icon => (36.0, 0.0, 14.0),
        };
        let icon_size = 16.0;
        let gap = 8.0;

        let (fg, bg, bg_hover, border) = match self.variant {
            ButtonVariant::Default => (t.primary_fg, t.primary, t.primary.gamma_multiply(0.9), None),
            ButtonVariant::Secondary => (t.fg, t.secondary, theme::lerp(t.secondary, t.muted_fg, 0.12), None),
            ButtonVariant::Outline => (t.fg, t.bg, t.accent, Some(t.input)),
            ButtonVariant::Ghost => (t.fg, Color32::TRANSPARENT, t.accent, None),
            ButtonVariant::Destructive => (t.destructive_fg, t.destructive, t.destructive.gamma_multiply(0.9), None),
            ButtonVariant::Link => (t.fg, Color32::TRANSPARENT, Color32::TRANSPARENT, None),
        };

        let galley = self.text.map(|s| {
            ui.painter().layout_no_wrap(s.to_owned(), fonts::font(font_size, fonts::Weight::Medium), fg)
        });
        let content_w = galley.as_ref().map_or(0.0, |g| g.size().x)
            + self.icon.map_or(0.0, |_| icon_size)
            + if galley.is_some() && self.icon.is_some() { gap } else { 0.0 };
        let width = if self.size == ButtonSize::Icon { height } else { (content_w + 2.0 * pad_x).max(self.min_width) };

        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), sense);
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let hovered = self.enabled && resp.hovered();
        let h = theme::anim(ui.ctx(), resp.id.with("hover"), hovered || self.active);
        let pressed = resp.is_pointer_button_down_on();
        let mut fill = theme::lerp(bg, bg_hover, h);
        if pressed {
            fill = theme::lerp(fill, bg_hover, 1.0);
        }
        let opacity = if self.enabled { 1.0 } else { 0.5 };
        let painter = ui.painter();
        painter.rect(
            rect,
            RADIUS,
            fill.gamma_multiply(opacity),
            border.map_or(Stroke::NONE, |c| Stroke::new(1.0, c.gamma_multiply(opacity))),
            StrokeKind::Inside,
        );
        if self.active {
            ui.painter().rect_stroke(rect.shrink(0.5), RADIUS, Stroke::new(1.0, t.ring), StrokeKind::Inside);
        }

        let fg = fg.gamma_multiply(opacity);
        let mut x = if self.left { rect.left() + 10.0 } else { rect.center().x - content_w / 2.0 };
        if let Some(icon) = self.icon {
            let r = egui::Rect::from_min_size(egui::pos2(x, rect.center().y - icon_size / 2.0), Vec2::splat(icon_size));
            paint_icon(ui, r, icon, icon_size, fg);
            x += icon_size + gap;
        }
        if let Some(g) = galley {
            let pos = egui::pos2(x, rect.center().y - g.size().y / 2.0);
            if self.variant == ButtonVariant::Link && hovered {
                let y = pos.y + g.size().y;
                painter.line_segment([egui::pos2(x, y), egui::pos2(x + g.size().x, y)], Stroke::new(1.0, fg));
            }
            painter.galley(pos, g, fg);
        }
        focus_ring(ui, &resp, RADIUS);
        if hovered && !egui::DragAndDrop::has_any_payload(ui.ctx()) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp
    }
}
