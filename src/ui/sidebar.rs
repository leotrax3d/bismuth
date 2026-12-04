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
            let mut any = library(ui, ed, &query);
            for cat in Category::ALL {
                let list: Vec<_> = actions::in_category(cat)
                    .filter(|a| query.is_empty() || fuzzy_match(&query, a.name()) || fuzzy_match(&query, cat.name()))
                    .collect();
                if list.is_empty() {
                    continue;
                }
                any = true;
                let open = !query.is_empty() || !ed.collapsed.contains(&cat);
                if category_header(ui, cat, open) && query.is_empty() {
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

fn category_header(ui: &mut Ui, cat: Category, open: bool) -> bool {
    let t = theme::current(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
    let h = theme::anim(ui.ctx(), resp.id.with("h"), resp.hovered());
    ui.painter().rect_filled(r, theme::RADIUS, theme::lerp(egui::Color32::TRANSPARENT, t.accent, h));
    let chevron = if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT };
    paint_icon(ui, Rect::from_center_size(egui::pos2(r.left() + 14.0, r.center().y), Vec2::splat(14.0)), chevron, 14.0, t.muted_fg);
    ui.painter().text(egui::pos2(r.left() + 28.0, r.center().y), egui::Align2::LEFT_CENTER, cat.name(), fonts::font(13.0, fonts::Weight::Medium), t.muted_fg);
    if resp.hovered() && !egui::DragAndDrop::has_any_payload(ui.ctx()) {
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
    let ib = Rect::from_center_size(egui::pos2(r.left() + 30.0, r.center().y), Vec2::splat(16.0));
    paint_icon(ui, ib, a.icon, 16.0, t.muted_fg.gamma_multiply(opacity));
    p.text(egui::pos2(ib.right() + 12.0, r.center().y), egui::Align2::LEFT_CENTER, a.name(), fonts::font(14.0, fonts::Weight::Regular), t.fg.gamma_multiply(opacity));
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

/// "My actions": user folders with stored keys. Drag an entry onto a key to use it.
/// Returns whether anything was shown (for the "no results" message).
fn library(ui: &mut Ui, ed: &mut Editor, query: &str) -> bool {
    let t = theme::current(ui.ctx());
    let searching = !query.is_empty();
    let matches = |k: &KeyConfig| !searching || fuzzy_match(query, &crate::profile::library::Library::label(k));
    if searching && !ed.library.folders.iter().any(|f| f.items.iter().any(matches)) {
        return false;
    }
    let mut changed = false;
    // Header: title and "new folder".
    ui.horizontal(|ui| {
        ui.set_height(32.0);
        ui.add_space(8.0);
        text(ui, tr("library.title"), 13.0, fonts::Weight::Medium, t.muted_fg);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let b = Button::icon_only(icons::FOLDER_PLUS).variant(ButtonVariant::Ghost).size(ButtonSize::Icon);
            if tooltip(ui.add(b), tr("library.new_folder")).clicked() {
                let n = ed.library.folders.len();
                ed.library.folders.push(crate::profile::library::Folder {
                    name: format!("{} {}", tr("library.folder"), n + 1),
                    items: Vec::new(),
                });
                ed.lib_rename = Some((n, format!("{} {}", tr("library.folder"), n + 1)));
                changed = true;
            }
        });
    });
    if ed.library.folders.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.vertical(|ui| muted(ui, tr("library.empty")));
        });
    }
    let mut remove_folder = None;
    let mut remove_item = None;
    for f in 0..ed.library.folders.len() {
        // Folder row: chevron, folder icon, name (double-click renames), delete on hover.
        let open = searching || !ed.lib_collapsed.contains(&f);
        if let Some((rf, buf)) = ed.lib_rename.as_mut()
            && *rf == f
        {
            let r = ui.add(Input::new(buf).width(ui.available_width() - 8.0).id_salt("lib-rename"));
            r.request_focus();
            if r.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let name = buf.trim().to_owned();
                if !name.is_empty() {
                    ed.library.folders[f].name = name;
                }
                ed.lib_rename = None;
                changed = true;
            }
        } else {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
            let h = theme::anim(ui.ctx(), resp.id.with("h"), resp.hovered());
            ui.painter().rect_filled(r, theme::RADIUS, theme::lerp(egui::Color32::TRANSPARENT, t.accent, h));
            let chevron = if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT };
            paint_icon(ui, Rect::from_center_size(egui::pos2(r.left() + 14.0, r.center().y), Vec2::splat(14.0)), chevron, 14.0, t.muted_fg);
            paint_icon(ui, Rect::from_center_size(egui::pos2(r.left() + 34.0, r.center().y), Vec2::splat(15.0)), icons::FOLDER, 15.0, t.muted_fg);
            ui.painter().text(
                egui::pos2(r.left() + 50.0, r.center().y),
                egui::Align2::LEFT_CENTER,
                &ed.library.folders[f].name,
                fonts::font(13.0, fonts::Weight::Medium),
                t.fg,
            );
            let del = Rect::from_center_size(egui::pos2(r.right() - 16.0, r.center().y), Vec2::splat(24.0));
            let del_resp = ui.interact(del, resp.id.with("del"), Sense::click());
            if h > 0.0 {
                paint_icon(ui, Rect::from_center_size(del.center(), Vec2::splat(13.0)), icons::TRASH_2, 13.0, t.muted_fg.gamma_multiply(h));
            }
            let del_resp = tooltip(del_resp, tr("library.delete_folder"));
            if del_resp.clicked() {
                remove_folder = Some(f);
            } else if resp.double_clicked() {
                ed.lib_rename = Some((f, ed.library.folders[f].name.clone()));
            } else if resp.clicked() && !searching {
                if open {
                    ed.lib_collapsed.insert(f);
                } else {
                    ed.lib_collapsed.remove(&f);
                }
            }
            if resp.hovered() && !egui::DragAndDrop::has_any_payload(ui.ctx()) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
        if !open {
            continue;
        }
        if ed.library.folders[f].items.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(50.0);
                muted(ui, tr("library.folder_empty"));
            });
            ui.add_space(4.0);
        }
        for i in 0..ed.library.folders[f].items.len() {
            let k = ed.library.folders[f].items[i].clone();
            if !matches(&k) {
                continue;
            }
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click_and_drag());
            resp.dnd_set_drag_payload(DragPayload::Preset(f, i));
            let h = theme::anim(ui.ctx(), resp.id.with("h"), resp.hovered());
            ui.painter().rect_filled(r, theme::RADIUS, theme::lerp(egui::Color32::TRANSPARENT, t.accent, h));
            let glyph = icons::glyph(&k.icon).or_else(|| actions::find(&k.action).map(|d| d.icon)).unwrap_or(icons::SQUARE_DASHED);
            let ib = Rect::from_center_size(egui::pos2(r.left() + 50.0, r.center().y), Vec2::splat(15.0));
            paint_icon(ui, ib, glyph, 15.0, t.muted_fg);
            ui.painter().text(
                egui::pos2(ib.right() + 10.0, r.center().y),
                egui::Align2::LEFT_CENTER,
                crate::profile::library::Library::label(&k),
                fonts::font(14.0, fonts::Weight::Regular),
                t.fg,
            );
            let del = Rect::from_center_size(egui::pos2(r.right() - 16.0, r.center().y), Vec2::splat(24.0));
            let del_resp = ui.interact(del, resp.id.with("del"), Sense::click());
            if h > 0.0 {
                paint_icon(ui, Rect::from_center_size(del.center(), Vec2::splat(13.0)), icons::X, 13.0, t.muted_fg.gamma_multiply(h));
            }
            if tooltip(del_resp, tr("library.remove")).clicked() {
                remove_item = Some((f, i));
            }
            if resp.hovered() && !egui::DragAndDrop::has_any_payload(ui.ctx()) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            let resp = tooltip(resp, tr("sidebar.drag_hint"));
            if resp.double_clicked()
                && let Some(idx) = ed.selected
            {
                ed.set_key(idx, Some(k.fresh_copy()));
            }
        }
    }
    if let Some((f, i)) = remove_item {
        ed.library.folders[f].items.remove(i);
        changed = true;
    }
    if let Some(f) = remove_folder {
        ed.library.folders.remove(f);
        ed.lib_collapsed.clear();
        ed.lib_rename = None;
        changed = true;
    }
    if changed {
        ed.library.save();
    }
    ui.add_space(4.0);
    !searching || ed.library.folders.iter().any(|f| f.items.iter().any(matches))
}
