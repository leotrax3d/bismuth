//! Right sidebar: searchable, collapsible action categories. Drag actions onto keys
//! (or double-click to assign to the selected key).

use super::components::*;
use super::components::command_palette::fuzzy_match;
use super::editor::{DragPayload, Editor};
use crate::actions::{self, Category};
use crate::i18n::tr;
use crate::profile::KeyConfig;
use crate::theme::{self, fonts, icons};
use eframe::egui::{self, Rect, Sense, Ui, Vec2};

pub fn sidebar(ui: &mut Ui, ed: &mut Editor) {
    let t = theme::current(ui.ctx());
    egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 16)).show(ui, |ui| {
        text(ui, tr("sidebar.title"), 16.0, fonts::Weight::SemiBold, t.fg);
        ui.add_space(8.0);
        ui.add(Input::new(&mut ed.search).placeholder(tr("input.search")).icon(icons::SEARCH).id_salt("action-search"));
        ui.add_space(8.0);
        let query = ed.search.trim().to_owned();
        scroll_area(ui, "actions", |ui| {
            let mut any = false;
            for cat in Category::ALL {
                let list: Vec<_> = actions::in_category(cat)
                    .filter(|a| query.is_empty() || fuzzy_match(&query, a.name()) || fuzzy_match(&query, cat.name()))
                    .collect();
                if list.is_empty() {
                    continue;
                }
                any = true;
                let open = !query.is_empty() || !ed.collapsed.contains(&cat);
                if category_header(ui, cat, list.len(), open) && query.is_empty() {
                    if open {
                        ed.collapsed.insert(cat);
                    } else {
                        ed.collapsed.remove(&cat);
                    }
                }
                let k = theme::anim(ui.ctx(), egui::Id::unique(("cat-open", cat)), open);
                if k > 0.0 {
                    // Ease the list in/out by clipping its height.
                    let full = list.len() as f32 * 38.0;
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), full * k), Sense::hover());
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(rect.min, Vec2::new(rect.width(), full))));
                    child.set_clip_rect(rect.intersect(ui.clip_rect()));
                    child.spacing_mut().item_spacing.y = 2.0;
                    for a in list {
                        action_row(&mut child, ed, a, k);
                    }
                }
                ui.add_space(4.0);
            }
            if !any {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| muted(ui, tr("sidebar.no_results")));
            }
        });
    });
}

fn category_header(ui: &mut Ui, cat: Category, count: usize, open: bool) -> bool {
    let t = theme::current(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
    let h = theme::anim(ui.ctx(), resp.id.with("h"), resp.hovered());
    ui.painter().rect_filled(r, theme::RADIUS, theme::lerp(egui::Color32::TRANSPARENT, t.accent, h));
    let chevron = if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT };
    paint_icon(ui, Rect::from_center_size(egui::pos2(r.left() + 14.0, r.center().y), Vec2::splat(14.0)), chevron, 14.0, t.muted_fg);
    paint_icon(ui, Rect::from_center_size(egui::pos2(r.left() + 34.0, r.center().y), Vec2::splat(16.0)), cat.icon(), 16.0, t.fg);
    ui.painter().text(egui::pos2(r.left() + 50.0, r.center().y), egui::Align2::LEFT_CENTER, cat.name(), fonts::font(14.0, fonts::Weight::Medium), t.fg);
    ui.painter().text(egui::pos2(r.right() - 10.0, r.center().y), egui::Align2::RIGHT_CENTER, count.to_string(), fonts::font(12.0, fonts::Weight::Regular), t.muted_fg);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn action_row(ui: &mut Ui, ed: &mut Editor, a: &'static actions::ActionDef, opacity: f32) {
    let t = theme::current(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::click_and_drag());
    resp.dnd_set_drag_payload(DragPayload::Action(a.id));
    let h = theme::anim(ui.ctx(), resp.id.with("h"), resp.hovered());
    let p = ui.painter();
    p.rect_filled(r, theme::RADIUS, theme::lerp(egui::Color32::TRANSPARENT, t.accent, h).gamma_multiply(opacity));
    let ib = Rect::from_min_size(egui::pos2(r.left() + 20.0, r.center().y - 14.0), Vec2::splat(28.0));
    p.rect(ib, 6.0, t.muted, egui::Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    paint_icon(ui, Rect::from_center_size(ib.center(), Vec2::splat(16.0)), a.icon, 16.0, t.fg.gamma_multiply(opacity));
    p.text(egui::pos2(ib.right() + 10.0, r.center().y), egui::Align2::LEFT_CENTER, a.name(), fonts::font(14.0, fonts::Weight::Regular), t.fg.gamma_multiply(opacity));
    if h > 0.0 {
        paint_icon(ui, Rect::from_center_size(egui::pos2(r.right() - 14.0, r.center().y), Vec2::splat(14.0)), icons::GRIP_VERTICAL, 14.0, t.muted_fg.gamma_multiply(h));
    }
    if resp.hovered() && !egui::DragAndDrop::has_any_payload(ui.ctx()) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    let resp = tooltip(resp, tr("sidebar.drag_hint"));
    if resp.double_clicked()
        && let Some(idx) = ed.selected
    {
        ed.set_key(idx, Some(KeyConfig::for_action(a.id)));
    }
}
