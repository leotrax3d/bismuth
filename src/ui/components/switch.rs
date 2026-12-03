use super::focus_ring;
use crate::theme;
use eframe::egui::{self, Response, Sense, Ui, Vec2, Widget};

pub struct Switch<'a> {
    on: &'a mut bool,
    label: Option<&'a str>,
}

impl<'a> Switch<'a> {
    pub fn new(on: &'a mut bool) -> Self {
        Self { on, label: None }
    }
    pub fn label(mut self, l: &'a str) -> Self {
        self.label = Some(l);
        self
    }
}

impl Widget for Switch<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = theme::current(ui.ctx());
        ui.horizontal(|ui| {
            let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(32.0, 18.0), Sense::click());
            if resp.clicked() || (resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Space))) {
                *self.on = !*self.on;
                resp.mark_changed();
            }
            let k = theme::anim(ui.ctx(), resp.id, *self.on);
            let p = ui.painter();
            p.rect_filled(rect, 9, theme::lerp(t.input, t.primary, k));
            let x = egui::lerp(rect.left() + 9.0..=rect.right() - 9.0, k);
            p.circle_filled(egui::pos2(x, rect.center().y), 7.5, t.bg);
            focus_ring(ui, &resp, 9);
            if let Some(l) = self.label {
                let lr = ui.label(l);
                if lr.clicked() {
                    *self.on = !*self.on;
                    resp.mark_changed();
                }
            }
            resp
        })
        .inner
    }
}
