use super::focus_ring;
use crate::theme;
use eframe::egui::{self, Response, Sense, Stroke, Ui, Vec2, Widget};
use std::ops::RangeInclusive;

pub struct Slider<'a> {
    value: &'a mut f32,
    range: RangeInclusive<f32>,
    step: f32,
    width: f32,
}

impl<'a> Slider<'a> {
    pub fn new(value: &'a mut f32, range: RangeInclusive<f32>) -> Self {
        Self { value, range, step: 1.0, width: 240.0 }
    }
    pub fn step(mut self, s: f32) -> Self {
        self.step = s;
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
}

impl Widget for Slider<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = theme::current(ui.ctx());
        let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(self.width, 20.0), Sense::click_and_drag());
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let track = egui::Rect::from_center_size(rect.center(), Vec2::new(rect.width() - 16.0, 6.0));
        let old = *self.value;
        if let Some(pos) = resp.interact_pointer_pos()
            && (resp.dragged() || resp.clicked())
        {
            let f = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            *self.value = lo + f * (hi - lo);
        }
        if resp.has_focus() {
            ui.input(|i| {
                if i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp) {
                    *self.value += self.step;
                }
                if i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown) {
                    *self.value -= self.step;
                }
            });
        }
        if self.step > 0.0 {
            *self.value = lo + ((*self.value - lo) / self.step).round() * self.step;
        }
        *self.value = self.value.clamp(lo, hi);
        if *self.value != old {
            resp.mark_changed();
        }
        let f = if hi > lo { (*self.value - lo) / (hi - lo) } else { 0.0 };
        let x = track.left() + f * track.width();
        let p = ui.painter();
        p.rect_filled(track, 3, t.secondary);
        p.rect_filled(egui::Rect::from_min_max(track.min, egui::pos2(x, track.max.y)), 3, t.primary);
        let hover = theme::anim(ui.ctx(), resp.id.with("h"), resp.hovered() || resp.dragged());
        let c = egui::pos2(x, rect.center().y);
        if hover > 0.0 {
            p.circle_filled(c, 8.0 + 4.0 * hover, t.ring.gamma_multiply(0.15 * hover));
        }
        p.circle(c, 8.0, t.bg, Stroke::new(1.5, t.primary));
        focus_ring(ui, &resp, 10);
        resp
    }
}
