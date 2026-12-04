use crate::theme::{self, RADIUS, fonts};
use eframe::egui::{self, Id, Response, Sense, Ui, Vec2, Widget};

/// Segmented tab list (shadcn `TabsList`). `selected` is an index into `labels`.
pub struct Tabs<'a> {
    id: Id,
    selected: &'a mut usize,
    labels: &'a [&'a str],
    fill: bool,
}

impl<'a> Tabs<'a> {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, selected: &'a mut usize, labels: &'a [&'a str]) -> Self {
        Self { id: Id::unique(id_salt), selected, labels, fill: false }
    }

    /// Stretch over the available width, all tabs equally wide.
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }
}

impl Widget for Tabs<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = theme::current(ui.ctx());
        let font = fonts::font(14.0, fonts::Weight::Medium);
        let mut widths: Vec<f32> = self
            .labels
            .iter()
            .map(|l| ui.painter().layout_no_wrap((*l).to_owned(), font.clone(), t.fg).size().x + 24.0)
            .collect();
        if self.fill && !widths.is_empty() {
            let each = (ui.available_width() - 8.0) / widths.len() as f32;
            widths.iter_mut().for_each(|w| *w = each);
        }
        let total: f32 = widths.iter().sum::<f32>() + 8.0;
        let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(total, 40.0), Sense::hover());
        ui.painter().rect_filled(rect, RADIUS, t.muted);

        let mut x = rect.left() + 4.0;
        let mut slots = Vec::with_capacity(widths.len());
        for (i, w) in widths.iter().enumerate() {
            let r = egui::Rect::from_min_size(egui::pos2(x, rect.top() + 4.0), Vec2::new(*w, 32.0));
            let tab = ui.interact(r, self.id.with(i), Sense::click());
            if tab.clicked() && *self.selected != i {
                *self.selected = i;
                resp.mark_changed();
            }
            if tab.hovered() && !egui::DragAndDrop::has_any_payload(ui.ctx()) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            slots.push((r, tab));
            x += w;
        }
        // Keyboard: arrows switch tabs when any tab has focus.
        if slots.iter().any(|(_, r)| r.has_focus()) {
            let n = self.labels.len();
            ui.input(|i| {
                if i.key_pressed(egui::Key::ArrowRight) {
                    *self.selected = (*self.selected + 1) % n;
                }
                if i.key_pressed(egui::Key::ArrowLeft) {
                    *self.selected = (*self.selected + n - 1) % n;
                }
            });
        }
        // Animated indicator.
        if let Some((target, _)) = slots.get(*self.selected) {
            let ctx = ui.ctx();
            let l = ctx.animate_value_with_time(self.id.with("l"), target.left(), theme::ANIM);
            let w = ctx.animate_value_with_time(self.id.with("w"), target.width(), theme::ANIM);
            let ind = egui::Rect::from_min_size(egui::pos2(l, target.top()), Vec2::new(w, target.height()));
            ui.painter().rect_filled(ind, RADIUS - 2, if t.is_dark() { t.bg } else { t.card });
            ui.painter().rect_stroke(ind, RADIUS - 2, egui::Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
        }
        for (i, (r, tab)) in slots.iter().enumerate() {
            let active = i == *self.selected;
            let color = if active || tab.hovered() { t.fg } else { t.muted_fg };
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, self.labels[i], font.clone(), color);
            super::focus_ring(ui, tab, RADIUS - 2);
        }
        resp
    }
}
