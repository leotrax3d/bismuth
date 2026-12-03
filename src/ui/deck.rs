//! Center area: device/profile toolbar, status banner, key grid from `KeyLayout`, page tabs.

use super::DeviceStatus;
use super::components::*;
use super::editor::{DragPayload, Editor};
use crate::actions;
use crate::device::KeyLayout;
use crate::i18n::tr;
use crate::profile::{KeyConfig, Profile};
use crate::theme::{self, fonts, icons};
use eframe::egui::{self, Align, Layout, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

const GAP: f32 = 12.0;

/// Returns a new brightness if the user changed it.
pub fn deck(ui: &mut Ui, ed: &mut Editor, status: &DeviceStatus, layout: KeyLayout, pressed: &[bool], brightness: &mut f32) -> Option<u8> {
    let mut changed = None;
    egui::Frame::new().inner_margin(egui::Margin::symmetric(24, 16)).show(ui, |ui| {
        changed = toolbar(ui, ed, status, brightness);
        ui.add_space(12.0);
        banner(ui, status);
        let avail = ui.available_size();
        let page_bar_h = 56.0;
        // Size keys to fit, with a sensible range; the grid always follows the layout.
        let (rows, cols) = (layout.rows as f32, layout.cols as f32);
        let by_w = (avail.x - GAP * (cols - 1.0)) / cols;
        let by_h = (avail.y - page_bar_h - GAP * (rows - 1.0)) / rows;
        let key = by_w.min(by_h).clamp(44.0, 112.0).floor();
        let grid = Vec2::new(cols * key + (cols - 1.0) * GAP, rows * key + (rows - 1.0) * GAP);
        ui.vertical_centered(|ui| {
            ui.add_space(((avail.y - page_bar_h - grid.y) / 2.0).max(8.0));
            let (rect, bg) = ui.allocate_exact_size(grid, Sense::click());
            if bg.clicked() {
                ed.selected = None;
            }
            key_grid(ui, ed, rect, key, layout, pressed);
            ui.add_space(20.0);
            page_bar(ui, ed, layout);
        });
    });
    rename_dialog(ui.ctx(), ed);
    changed
}

fn toolbar(ui: &mut Ui, ed: &mut Editor, status: &DeviceStatus, brightness: &mut f32) -> Option<u8> {
    let t = theme::current(ui.ctx());
    let mut changed = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        // Device selector (one entry per connected device; MK.2 only for now).
        let dev_label = match status {
            DeviceStatus::Connected(info) => format!("{} · {}", info.model_name, info.serial),
            DeviceStatus::Busy { model_name, .. } => format!("{model_name} · {}", tr("device.busy")),
            _ => tr("device.none").to_owned(),
        };
        let mut dev = 0;
        ui.add(Select::new("device-select", &mut dev, &[dev_label.as_str()]).width(220.0));

        let names: Vec<&str> = ed.profiles.iter().map(|p| p.name.as_str()).collect();
        let mut sel = ed.profile;
        if ui.add(Select::new("profile-select", &mut sel, &names).width(180.0)).changed() {
            ed.set_profile(sel);
        }
        if tooltip(ui.add(Button::icon_only(icons::PLUS).variant(ButtonVariant::Ghost).size(ButtonSize::Icon)), tr("profile.new")).clicked() {
            let n = ed.current().pages[0].keys.len();
            let name = format!("{} {}", tr("profile.default"), ed.profiles.len() + 1);
            ed.profiles.push(Profile::new(name, n));
            ed.set_profile(ed.profiles.len() - 1);
        }
        if tooltip(ui.add(Button::icon_only(icons::PENCIL).variant(ButtonVariant::Ghost).size(ButtonSize::Icon)), tr("profile.rename")).clicked() {
            ed.rename_buf = ed.current().name.clone();
            ed.rename_open = true;
        }
        let can_delete = ed.profiles.len() > 1;
        if tooltip(
            ui.add(Button::icon_only(icons::TRASH_2).variant(ButtonVariant::Ghost).size(ButtonSize::Icon).enabled(can_delete)),
            tr("profile.delete"),
        )
        .clicked()
        {
            ed.profiles.remove(ed.profile);
            ed.set_profile(ed.profile.saturating_sub(1));
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (label, variant) = match status {
                DeviceStatus::Connected(_) => (tr("device.connected"), BadgeVariant::Success),
                DeviceStatus::Busy { .. } => (tr("device.busy"), BadgeVariant::Destructive),
                DeviceStatus::Error(_) => (tr("device.error"), BadgeVariant::Destructive),
                DeviceStatus::Searching => (tr("device.disconnected"), BadgeVariant::Outline),
            };
            ui.add(Badge::new(label).variant(variant));
            if matches!(status, DeviceStatus::Connected(_)) {
                ui.add_space(8.0);
                if ui.add(Slider::new(brightness, 0.0..=100.0).step(5.0).width(120.0)).changed() {
                    changed = Some(*brightness as u8);
                }
                tooltip(icon(ui, icons::SUN, 16.0, t.muted_fg), tr("device.brightness"));
            }
        });
    });
    changed
}

/// Clear, prominent notice when no device is usable (esp. when the Elgato app holds it).
fn banner(ui: &mut Ui, status: &DeviceStatus) {
    let t = theme::current(ui.ctx());
    let (ic, color, title, body): (&str, _, &str, String) = match status {
        DeviceStatus::Connected(_) => return,
        DeviceStatus::Searching => (icons::USB, t.muted_fg, tr("device.searching"), tr("device.searching.hint").to_owned()),
        DeviceStatus::Busy { elgato_app_running, .. } => {
            let mut b = tr(if *elgato_app_running { "device.busy.elgato" } else { "device.busy.other" }).to_owned();
            if cfg!(target_os = "linux") {
                b = format!("{b} {}", tr("device.busy.linux"));
            }
            (icons::TRIANGLE_ALERT, t.destructive, tr("device.busy"), b)
        }
        DeviceStatus::Error(msg) => (icons::CIRCLE_ALERT, t.destructive, tr("device.error"), msg.clone()),
    };
    let border = if color == t.muted_fg { t.border } else { color };
    egui::Frame::new()
        .fill(t.card)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(theme::RADIUS)
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                icon(ui, ic, 16.0, color);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    text(ui, title, 14.0, fonts::Weight::Medium, if color == t.muted_fg { t.fg } else { color });
                    muted(ui, &body);
                });
            });
        });
}

fn key_grid(ui: &mut Ui, ed: &mut Editor, rect: Rect, key: f32, layout: KeyLayout, pressed: &[bool]) {
    let t = theme::current(ui.ctx());
    let ctx = ui.ctx().clone();
    let radius = (key * 0.14).round().clamp(8.0, 16.0);
    for idx in 0..layout.key_count() {
        let (r, c) = layout.position(idx as u8);
        let min = rect.min + Vec2::new(c as f32 * (key + GAP), r as f32 * (key + GAP));
        let kr = Rect::from_min_size(min, Vec2::splat(key));
        let resp = ui.interact(kr, ui.scope_id().with(("deck-key", idx)), Sense::click_and_drag());
        let cfg = ed.key(idx).cloned();

        if cfg.is_some() {
            resp.dnd_set_drag_payload(DragPayload::Key(idx));
        }
        if resp.clicked() || resp.drag_started() {
            ed.selected = Some(idx);
        }
        let hovering_drop = resp.dnd_hover_payload::<DragPayload>().is_some_and(|p| *p != DragPayload::Key(idx));
        if let Some(p) = resp.dnd_release_payload::<DragPayload>() {
            match &*p {
                DragPayload::Action(id) => ed.set_key(idx, Some(KeyConfig::for_action(id))),
                DragPayload::Key(from) => {
                    let page = ed.page;
                    ed.current_mut().swap(page, *from, idx);
                }
            }
            ed.selected = Some(idx);
        }
        context_menu(&resp, ed, idx);

        // Paint: pressed keys sink slightly and shimmer (live feedback from the device).
        let down = pressed.get(idx).copied().unwrap_or(false);
        let k = theme::anim(&ctx, egui::Id::unique(("deck-key-down", idx)), down);
        let hov = theme::anim(&ctx, egui::Id::unique(("deck-key-hover", idx)), resp.hovered() || hovering_drop);
        let kr = kr.shrink(3.0 * k);
        let being_dragged = resp.dragged() && egui::DragAndDrop::has_any_payload(&ctx);
        let painter = ui.painter();
        match &cfg {
            Some(cfg) => {
                let tex = ed.images.get(&ctx, &cfg.visual(), layout.key_size).0.id();
                let tint = if being_dragged { egui::Color32::from_white_alpha(90) } else { egui::Color32::WHITE };
                egui::Image::new((tex, kr.size())).corner_radius(radius).tint(tint).paint_at(ui, kr);
                painter.rect_stroke(kr, radius, Stroke::new(1.0, theme::lerp(t.border, t.ring, hov * 0.6)), StrokeKind::Inside);
            }
            None => {
                painter.rect(kr, radius, theme::lerp(t.card, t.muted, hov), Stroke::new(1.0, t.border), StrokeKind::Inside);
                if hov > 0.0 {
                    paint_icon(ui, Rect::from_center_size(kr.center(), Vec2::splat(20.0)), icons::PLUS, 20.0, t.muted_fg.gamma_multiply(hov));
                }
            }
        }
        if hovering_drop {
            painter.rect_stroke(kr.expand(2.0), radius + 2.0, Stroke::new(2.0, t.ring), StrokeKind::Outside);
        }
        let sel = theme::anim(&ctx, egui::Id::unique(("deck-key-sel", idx)), ed.selected == Some(idx));
        if sel > 0.0 || k > 0.0 {
            theme::shimmer_stroke(ui, kr.expand(3.0), radius + 3.0, 2.0, sel.max(k), down);
        }
        if resp.hovered() && !egui::DragAndDrop::has_any_payload(&ctx) {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
}

fn menu_item(ui: &mut Ui, ic: &'static str, label: &str, enabled: bool) -> bool {
    let b = Button::new(label).icon(ic).variant(ButtonVariant::Ghost).size(ButtonSize::Sm).min_width(180.0).enabled(enabled);
    let clicked = ui.add(b).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

fn context_menu(resp: &egui::Response, ed: &mut Editor, idx: usize) {
    resp.context_menu(|ui| {
        ed.selected = Some(idx);
        let has = ed.key(idx).is_some();
        ui.spacing_mut().item_spacing.y = 2.0;
        if menu_item(ui, icons::COPY, tr("key.copy"), has) {
            ed.clipboard = ed.key(idx).cloned();
        }
        if menu_item(ui, icons::CLIPBOARD_PASTE, tr("key.paste"), ed.clipboard.is_some()) {
            let c = ed.clipboard.clone();
            ed.set_key(idx, c);
        }
        if menu_item(ui, icons::COPY, tr("key.cut"), has) {
            ed.clipboard = ed.key(idx).cloned();
            ed.set_key(idx, None);
        }
        separator(ui);
        if menu_item(ui, icons::TRASH_2, tr("key.clear"), has) {
            ed.set_key(idx, None);
        }
    });
}

fn page_bar(ui: &mut Ui, ed: &mut Editor, layout: KeyLayout) {
    let labels: Vec<String> = (1..=ed.current().pages.len()).map(|i| format!("{} {i}", tr("page.label"))).collect();
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let mut page = ed.page;
    // Center the row: measure roughly via a horizontal layout in a centered container.
    ui.horizontal(|ui| {
        let width = refs.iter().map(|l| l.len() as f32 * 7.5 + 24.0).sum::<f32>() + 8.0 + 2.0 * 44.0;
        ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
        if ui.add(Tabs::new("pages", &mut page, &refs)).changed() {
            ed.set_page(page);
            ed.selected = None;
        }
        if tooltip(ui.add(Button::icon_only(icons::PLUS).variant(ButtonVariant::Ghost).size(ButtonSize::Icon)), tr("page.add")).clicked() {
            let p = ed.current_mut().add_page(layout.key_count());
            ed.set_page(p);
            ed.selected = None;
        }
        let can = ed.current().pages.len() > 1;
        if tooltip(
            ui.add(Button::icon_only(icons::TRASH_2).variant(ButtonVariant::Ghost).size(ButtonSize::Icon).enabled(can)),
            tr("page.delete"),
        )
        .clicked()
        {
            let p = ed.page;
            ed.current_mut().remove_page(p);
            ed.set_page(p.saturating_sub(1));
            ed.selected = None;
        }
    });
}

fn rename_dialog(ctx: &egui::Context, ed: &mut Editor) {
    let mut open = ed.rename_open;
    let mut apply = false;
    Dialog::new("rename-profile", tr("profile.rename")).width(360.0).show(ctx, &mut open, |ui, open| {
        let r = ui.add(Input::new(&mut ed.rename_buf).placeholder(tr("input.placeholder")).id_salt("rename-input"));
        r.request_focus();
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.add_space(16.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(Button::new(tr("button.save"))).clicked() || enter {
                apply = true;
                *open = false;
            }
            if ui.add(Button::new(tr("button.cancel")).variant(ButtonVariant::Outline)).clicked() {
                *open = false;
            }
        });
    });
    if apply && !ed.rename_buf.trim().is_empty() {
        let name = ed.rename_buf.trim().to_owned();
        ed.current_mut().name = name;
    }
    ed.rename_open = open;
}

/// Floating preview under the pointer while something is dragged.
pub fn drag_ghost(ctx: &egui::Context, ed: &mut Editor, layout: KeyLayout) {
    let Some(payload) = egui::DragAndDrop::payload::<DragPayload>(ctx) else { return };
    let Some(pos) = ctx.pointer_interact_pos() else { return };
    let t = theme::current(ctx);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("drag-ghost")));
    let r = Rect::from_center_size(pos + Vec2::new(0.0, 0.0), Vec2::splat(56.0));
    match &*payload {
        DragPayload::Key(idx) => {
            if let Some(cfg) = ed.key(*idx).cloned() {
                let tex = ed.images.get(ctx, &cfg.visual(), layout.key_size).0.id();
                painter.image(tex, r, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::from_white_alpha(220));
            }
        }
        DragPayload::Action(id) => {
            let Some(def) = actions::find(id) else { return };
            painter.rect(r, theme::RADIUS + 4, t.muted, Stroke::new(1.0, t.ring), StrokeKind::Inside);
            painter.text(r.center(), egui::Align2::CENTER_CENTER, def.icon, fonts::icon_font(24.0), t.fg);
        }
    }
    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
}
