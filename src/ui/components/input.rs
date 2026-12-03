use super::paint_icon;
use crate::theme::{self, RADIUS, fonts};
use eframe::egui::{self, Frame, Response, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, Widget};

pub struct Input<'a> {
    text: &'a mut String,
    placeholder: &'a str,
    icon: Option<&'static str>,
    width: Option<f32>,
    password: bool,
    id_salt: Option<&'a str>,
}

impl<'a> Input<'a> {
    pub fn new(text: &'a mut String) -> Self {
        Self { text, placeholder: "", icon: None, width: None, password: false, id_salt: None }
    }
    pub fn placeholder(mut self, p: &'a str) -> Self {
        self.placeholder = p;
        self
    }
    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub fn password(mut self, p: bool) -> Self {
        self.password = p;
        self
    }
    pub fn id_salt(mut self, s: &'a str) -> Self {
        self.id_salt = Some(s);
        self
    }
}

impl Widget for Input<'_> {
    /// Returns the inner text edit's response (focus, changed, …).
    fn ui(self, ui: &mut Ui) -> Response {
        let t = theme::current(ui.ctx());
        let width = self.width.unwrap_or_else(|| ui.available_width());
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
        let left = if self.icon.is_some() { 36.0 } else { 12.0 };
        let inner = egui::Rect::from_min_max(rect.min + Vec2::new(left, 0.0), rect.max - Vec2::new(12.0, 0.0));
        let mut edit = TextEdit::singleline(self.text)
            .frame(Frame::NONE)
            .font(fonts::font(14.0, fonts::Weight::Regular))
            .text_color(t.fg)
            .hint_text(egui::RichText::new(self.placeholder).color(t.muted_fg))
            .password(self.password)
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(inner.width());
        if let Some(s) = self.id_salt {
            edit = edit.id_salt(s);
        }
        let resp = ui.put(inner, edit);
        let focus = theme::anim(ui.ctx(), resp.id.with("focus"), resp.has_focus());
        let p = ui.painter();
        p.rect(rect, RADIUS, egui::Color32::TRANSPARENT, Stroke::new(1.0, theme::lerp(t.input, t.ring, focus)), StrokeKind::Inside);
        if focus > 0.0 {
            p.rect_stroke(rect.expand(2.0), RADIUS + 2, Stroke::new(2.0, t.ring.gamma_multiply(0.35 * focus)), StrokeKind::Outside);
        }
        if let Some(icon) = self.icon {
            let r = egui::Rect::from_center_size(egui::pos2(rect.left() + 20.0, rect.center().y), Vec2::splat(16.0));
            paint_icon(ui, r, icon, 16.0, t.muted_fg);
        }
        resp
    }
}
