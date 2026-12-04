//! Center area: device/profile toolbar, status banner, key grid from `KeyLayout`, page tabs.

use super::DeviceStatus;
use super::components::*;
use super::editor::{DragPayload, Editor, FileTarget};
use crate::actions;
use crate::device::KeyLayout;
use crate::i18n::tr;
use crate::profile::{KeyConfig, Profile};
use crate::theme::{self, fonts, icons};
use eframe::egui::{self, Align, Layout, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

const GAP: f32 = 12.0;

pub fn deck(
    ui: &mut Ui,
    ed: &mut Editor,
    status: &DeviceStatus,
    layout: KeyLayout,
    pressed: &[bool],
) {
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(24, 16))
        .show(ui, |ui| {
            toolbar(ui, ed, status);
            ui.add_space(12.0);
            banner(ui, status);
            let avail = ui.available_size();
            let page_bar_h = 56.0;
            // Size keys to fit, with a sensible range; the grid always follows the layout.
            let (rows, cols) = (layout.rows as f32, layout.cols as f32);
            let by_w = (avail.x - GAP * (cols - 1.0)) / cols;
            let by_h = (avail.y - page_bar_h - GAP * (rows - 1.0)) / rows;
            let key = by_w.min(by_h).clamp(44.0, 112.0).floor();
            let grid = Vec2::new(
                cols * key + (cols - 1.0) * GAP,
                rows * key + (rows - 1.0) * GAP,
            );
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
}

pub fn import_profile(ctx: &egui::Context, ed: &Editor) {
    ed.files.open(
        ctx,
        FileTarget::ImportProfile,
        Some((tr("file.profile"), &["toml"])),
    );
}

pub fn export_profile(ctx: &egui::Context, ed: &Editor) {
    let name = ed.current().name.trim();
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    ed.files.save(
        ctx,
        FileTarget::ExportProfile(ed.profile),
        format!("{}.toml", if safe.is_empty() { "profile" } else { &safe }),
    );
}

fn toolbar(
    ui: &mut Ui,
    ed: &mut Editor,
    status: &DeviceStatus,
) {
    let t = theme::current(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        // Device selector (one entry per connected device; MK.2 only for now).
        let fallback = match status {
            DeviceStatus::Busy { model_name, .. } => format!("{model_name} Â· {}", tr("device.busy")),
            _ => tr("device.none").to_owned(),
        };
        let labels: Vec<&str> = if ed.devices.is_empty() {
            vec![fallback.as_str()]
        } else {
            ed.devices.iter().map(String::as_str).collect()
        };
        let mut dev = ed.device.min(labels.len() - 1);
        let r = ui.add(Select::new("device-select", &mut dev, &labels).width(200.0));
        if r.changed() && !ed.devices.is_empty() {
            ed.device_pick = Some(dev);
        }
        if let DeviceStatus::Connected(info) = status {
            tooltip(r, &format!("{} {}", tr("device.serial"), info.serial));
        }

        // Only profiles for this deck's grid.
        let vis = ed.visible();
        let names: Vec<&str> = vis.iter().map(|&i| ed.profiles[i].name.as_str()).collect();
        let mut sel = vis.iter().position(|&i| i == ed.profile).unwrap_or(0);
        if !names.is_empty() && ui.add(Select::new("profile-select", &mut sel, &names).width(180.0)).changed() {
            ed.set_profile(vis[sel]);
        }
        let plus = tooltip(
            ui.add(
                Button::icon_only(icons::PLUS)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Icon),
            ),
            tr("profile.new"),
        );
        egui::Popup::menu(&plus).show(|ui| {
            ui.set_width(200.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            let mut made = None;
            if menu_item(ui, icons::PLUS, tr("profile.empty"), true) {
                let n = ed.current().pages[0].keys.len();
                let name = format!("{} {}", tr("profile.default"), ed.profiles.len() + 1);
                made = Some(Profile::new(name, n));
            }
            separator(ui);
            for t in crate::profile::templates::Template::ALL {
                if menu_item(ui, icons::LAYOUT_TEMPLATE, t.name(), true) {
                    let cols = ed.cols();
                    let rows = ed.current().pages[0].keys.len() / cols.max(1);
                    made = Some(crate::profile::templates::build(t, rows, cols));
                }
            }
            if let Some(mut p) = made {
                p.grid = ed.grid.clone();
                ed.profiles.push(p);
                ed.set_profile(ed.profiles.len() - 1);
            }
        });
        if tooltip(
            ui.add(
                Button::icon_only(icons::PENCIL)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Icon),
            ),
            tr("profile.edit"),
        )
        .clicked()
        {
            ed.rename_buf = ed.current().name.clone();
            ed.apps_buf = ed.current().apps.join(", ");
            ed.rename_open = true;
        }
        let more = tooltip(
            ui.add(
                Button::icon_only(icons::ELLIPSIS)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Icon),
            ),
            tr("profile.more"),
        );
        egui::Popup::menu(&more).show(|ui| {
            ui.set_width(200.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            if menu_item(ui, icons::COPY_PLUS, tr("profile.duplicate"), true) {
                ed.duplicate_profile();
            }
            if menu_item(ui, icons::FILE_INPUT, tr("profile.import"), true) {
                import_profile(ui.ctx(), ed);
            }
            if menu_item(ui, icons::FILE_OUTPUT, tr("profile.export"), true) {
                export_profile(ui.ctx(), ed);
            }
            if menu_item(ui, icons::DOWNLOAD, tr("import.title"), true) {
                ed.elgato_request = true;
            }
            separator(ui);
            if menu_item(ui, icons::TRASH_2, tr("profile.delete"), ed.visible().len() > 1) {
                ed.profiles.remove(ed.profile);
                let first = ed.visible()[0];
                ed.set_profile(first);
            }
        });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // Status only when something needs attention; a connected deck says nothing.
            let problem = match status {
                DeviceStatus::Connected(_) => None,
                DeviceStatus::Busy { .. } => Some((tr("device.busy"), t.destructive)),
                DeviceStatus::Error(_) => Some((tr("device.error"), t.destructive)),
                DeviceStatus::Searching => Some((tr("device.disconnected"), t.muted_fg)),
            };
            if let Some((label, color)) = problem {
                text(ui, label, 13.0, fonts::Weight::Regular, color);
            }
        });
    });
}

/// Clear, prominent notice when no device is usable (esp. when the Elgato app holds it).
fn banner(ui: &mut Ui, status: &DeviceStatus) {
    let t = theme::current(ui.ctx());
    let (ic, color, title, body): (&str, _, &str, String) = match status {
        DeviceStatus::Connected(_) => return,
        DeviceStatus::Searching => (
            icons::USB,
            t.muted_fg,
            tr("device.searching"),
            tr("device.searching.hint").to_owned(),
        ),
        DeviceStatus::Busy {
            elgato_app_running, ..
        } => {
            let mut b = tr(if *elgato_app_running {
                "device.busy.elgato"
            } else {
                "device.busy.other"
            })
            .to_owned();
            if cfg!(target_os = "linux") {
                b = format!("{b} {}", tr("device.busy.linux"));
            }
            (icons::TRIANGLE_ALERT, t.destructive, tr("device.busy"), b)
        }
        DeviceStatus::Error(msg) => (
            icons::CIRCLE_ALERT,
            t.destructive,
            tr("device.error"),
            msg.clone(),
        ),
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
                    text(
                        ui,
                        title,
                        14.0,
                        fonts::Weight::Medium,
                        if color == t.muted_fg { t.fg } else { color },
                    );
                    muted(ui, &body);
                });
            });
        });
}

fn key_grid(
    ui: &mut Ui,
    ed: &mut Editor,
    rect: Rect,
    key: f32,
    layout: KeyLayout,
    pressed: &[bool],
) {
    let t = theme::current(ui.ctx());
    let ctx = ui.ctx().clone();
    let radius = (key * 0.14).round().clamp(8.0, 16.0);
    for idx in 0..layout.key_count() {
        let (r, c) = layout.position(idx as u8);
        let min = rect.min + Vec2::new(c as f32 * (key + GAP), r as f32 * (key + GAP));
        let kr = Rect::from_min_size(min, Vec2::splat(key));
        let resp = ui.interact(
            kr,
            ui.scope_id().with(("deck-key", idx)),
            Sense::click_and_drag(),
        );
        let cfg = ed.key(idx).cloned();

        if cfg.is_some() {
            resp.dnd_set_drag_payload(DragPayload::Key(idx));
        }
        if resp.clicked() || resp.drag_started() {
            ed.selected = Some(idx);
        }
        if resp.double_clicked()
            && let Some(id) = cfg.as_ref().and_then(KeyConfig::folder_id)
        {
            ed.open_folder(id);
            return;
        }
        let hovering_drop = resp
            .dnd_hover_payload::<DragPayload>()
            .is_some_and(|p| *p != DragPayload::Key(idx));
        if let Some(p) = resp.dnd_release_payload::<DragPayload>() {
            match &*p {
                DragPayload::Action(id) => ed.set_key(idx, Some(KeyConfig::for_action(id))),
                DragPayload::Preset(f, i) => {
                    if let Some(k) = ed.library.folders.get(*f).and_then(|f| f.items.get(*i)).map(KeyConfig::fresh_copy) {
                        ed.set_key(idx, Some(k));
                    }
                }
                DragPayload::Key(from) => {
                    let page = ed.page;
                    ed.current_mut().swap(page, *from, idx);
                }
            }
            ed.selected = Some(idx);
        }
        context_menu(&resp, ed, idx);

        // Page change: keys settle in a left-to-right wave (like the device).
        // New content on a key pops in.
        let view = (ed.profile, ed.page);
        let wave = theme::transition(&ctx, egui::Id::unique(("deck-wave", idx)), view, c as f32 * 0.012 + r as f32 * 0.006, 0.15);
        let content = cfg.as_ref().map(|k| (k.action.clone(), k.icon.clone(), k.image.clone()));
        let pop = theme::transition(&ctx, egui::Id::unique(("deck-pop", idx, view)), content, 0.0, 0.12);
        let appear = wave.min(pop);
        let kr = Rect::from_center_size(
            kr.center() + Vec2::new(0.0, (1.0 - wave) * 2.0),
            kr.size() * (0.98 + 0.02 * appear),
        );
        let fade = 0.7 + 0.3 * wave;

        // Paint: pressed keys sink slightly (live feedback from the device); hovered keys lift.
        let down = pressed.get(idx).copied().unwrap_or(false);
        let k = theme::anim(&ctx, egui::Id::unique(("deck-key-down", idx)), down);
        let hov = theme::anim(
            &ctx,
            egui::Id::unique(("deck-key-hover", idx)),
            resp.hovered() || hovering_drop,
        );
        let kr = kr.shrink(1.5 * k).expand(0.5 * hov * (1.0 - k));
        let being_dragged = resp.dragged() && egui::DragAndDrop::has_any_payload(&ctx);
        let painter = ui.painter();
        // Keys under a wide chart show their part of it.
        let covered = cfg.is_none() && ed.chart_owner(idx).is_some();
        match &cfg {
            _ if cfg.is_some() || covered => {
                // Same icon animation as on the device (spin, hop, pulse).
                let mut v = ed.visual(idx);
                if let Some((angle, scale, dy)) = ed.deck_anim.icon_fx(idx) {
                    (v.icon_angle, v.icon_scale, v.icon_dy) = (angle, scale, dy);
                    ctx.request_repaint();
                }
                let tex = ed.images.get(&ctx, &v, super::editor::screen_px(&ctx, key + 3.0)).0.id();
                let tint = if being_dragged {
                    egui::Color32::from_white_alpha(90)
                } else {
                    egui::Color32::WHITE.gamma_multiply(fade)
                };
                egui::Image::new((tex, kr.size()))
                    .corner_radius(radius)
                    .tint(tint)
                    .paint_at(ui, kr);
                painter.rect_stroke(
                    kr,
                    radius,
                    Stroke::new(1.0, theme::lerp(t.border, t.ring, hov * 0.6)),
                    StrokeKind::Inside,
                );
            }
            _ => {
                painter.rect(
                    kr,
                    radius,
                    theme::lerp(t.card, t.muted, hov),
                    Stroke::new(1.0, t.border),
                    StrokeKind::Inside,
                );
                if hov > 0.0 {
                    paint_icon(
                        ui,
                        Rect::from_center_size(kr.center(), Vec2::splat(20.0)),
                        icons::PLUS,
                        20.0,
                        t.muted_fg.gamma_multiply(hov),
                    );
                }
            }
        }
        if hovering_drop {
            painter.rect_stroke(
                kr.expand(2.0),
                radius + 2.0,
                Stroke::new(2.0, t.ring),
                StrokeKind::Outside,
            );
        }
        let sel = theme::anim(
            &ctx,
            egui::Id::unique(("deck-key-sel", idx)),
            ed.selected == Some(idx),
        );
        if sel > 0.0 || k > 0.0 {
            ui.painter().rect_stroke(
                kr.expand(3.0),
                radius + 3.0,
                Stroke::new(2.0, t.ring.gamma_multiply(sel.max(k))),
                StrokeKind::Outside,
            );
        }
        if resp.hovered() && !egui::DragAndDrop::has_any_payload(&ctx) {
            // Assigned keys can be dragged, empty ones only selected.
            ctx.set_cursor_icon(if cfg.is_some() { egui::CursorIcon::Grab } else { egui::CursorIcon::PointingHand });
        }
    }
}

pub fn menu_item(ui: &mut Ui, ic: &'static str, label: &str, enabled: bool) -> bool {
    let b = Button::new(label)
        .icon(ic)
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::Sm)
        .min_width(ui.available_width().clamp(180.0, 220.0))
        .left()
        .enabled(enabled);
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
        if menu_item(ui, icons::PLAY, tr("key.run"), has) {
            ed.run_request = Some(idx);
        }
        if let Some(id) = ed.key(idx).and_then(KeyConfig::folder_id)
            && menu_item(ui, icons::FOLDER_OPEN, tr("folder.open"), true)
        {
            ed.open_folder(id);
        }
        separator(ui);
        if menu_item(ui, icons::COPY, tr("key.copy"), has) {
            ed.clipboard = ed.key(idx).cloned();
        }
        if menu_item(
            ui,
            icons::CLIPBOARD_PASTE,
            tr("key.paste"),
            ed.clipboard.is_some(),
        ) {
            let c = ed.clipboard.clone();
            ed.set_key(idx, c);
        }
        if menu_item(ui, icons::COPY, tr("key.cut"), has) {
            ed.clipboard = ed.key(idx).cloned();
            ed.set_key(idx, None);
        }
        separator(ui);
        if menu_item(ui, icons::COPY_PLUS, tr("key.duplicate"), has) {
            ed.duplicate_key(idx);
        }
        if menu_item(ui, icons::TRASH_2, tr("key.clear"), has) {
            ed.set_key(idx, None);
        }
    });
}

fn page_bar(ui: &mut Ui, ed: &mut Editor, layout: KeyLayout) {
    if ed.in_folder() {
        let name = ed.current().pages[ed.page].name.clone();
        ui.horizontal(|ui| {
            let width = 120.0 + name.len() as f32 * 7.5;
            ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
            if ui
                .add(
                    Button::new(tr("folder.back"))
                        .icon(icons::ARROW_LEFT)
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::Sm),
                )
                .clicked()
            {
                ed.back();
            }
            ui.add(Badge::new(&name).variant(BadgeVariant::Secondary));
        });
        return;
    }
    let tabs = ed.current().tab_pages();
    let labels: Vec<String> = (1..=tabs.len())
        .map(|i| format!("{} {i}", tr("page.label")))
        .collect();
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let mut tab = tabs.iter().position(|&p| p == ed.page).unwrap_or(0);
    ui.horizontal(|ui| {
        let width = refs
            .iter()
            .map(|l| l.len() as f32 * 7.5 + 24.0)
            .sum::<f32>()
            + 8.0
            + 3.0 * 44.0;
        ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
        if ui.add(Tabs::new("pages", &mut tab, &refs)).changed() {
            ed.goto_tab(tab);
        }
        if tooltip(
            ui.add(
                Button::icon_only(icons::PLUS)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Icon),
            ),
            tr("page.add"),
        )
        .clicked()
        {
            let p = ed.current_mut().add_page(layout.key_count());
            ed.set_page(p);
            ed.selected = None;
        }
        if tooltip(
            ui.add(Button::icon_only(icons::COPY_PLUS).variant(ButtonVariant::Ghost).size(ButtonSize::Icon)),
            tr("page.duplicate"),
        )
        .clicked()
        {
            ed.duplicate_page();
        }
        let can = tabs.len() > 1;
        if tooltip(
            ui.add(
                Button::icon_only(icons::TRASH_2)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Icon)
                    .enabled(can),
            ),
            tr("page.delete"),
        )
        .clicked()
        {
            let p = ed.page;
            ed.current_mut().remove_page(p);
            ed.goto_tab(tab.saturating_sub(1));
        }
    });
}

fn rename_dialog(ctx: &egui::Context, ed: &mut Editor) {
    let mut open = ed.rename_open;
    let mut apply = false;
    Dialog::new("rename-profile", tr("profile.edit"))
        .width(420.0)
        .show(ctx, &mut open, |ui, open| {
            muted(ui, tr("profile.name"));
            let r = ui.add(
                Input::new(&mut ed.rename_buf)
                    .placeholder(tr("input.placeholder"))
                    .id_salt("rename-input"),
            );
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(12.0);
            muted(ui, tr("profile.apps"));
            ui.add(
                Input::new(&mut ed.apps_buf)
                    .placeholder("obs64.exe, discord.exe")
                    .id_salt("apps-input"),
            );
            ui.add_space(16.0);
            footer(ui, |ui| {
                if ui.add(Button::new(tr("button.save"))).clicked() || enter {
                    apply = true;
                    *open = false;
                }
                if ui
                    .add(Button::new(tr("button.cancel")).variant(ButtonVariant::Outline))
                    .clicked()
                {
                    *open = false;
                }
            });
        });
    if apply && !ed.rename_buf.trim().is_empty() {
        let name = ed.rename_buf.trim().to_owned();
        let apps = ed
            .apps_buf
            .split([',', ';', '\n'])
            .map(|a| a.trim().to_lowercase())
            .filter(|a| !a.is_empty())
            .collect();
        let p = ed.current_mut();
        p.name = name;
        p.apps = apps;
    }
    ed.rename_open = open;
}

/// Floating preview under the pointer while something is dragged.
pub fn drag_ghost(ctx: &egui::Context, ed: &mut Editor, layout: KeyLayout) {
    let Some(payload) = egui::DragAndDrop::payload::<DragPayload>(ctx) else {
        return;
    };
    let Some(pos) = ctx.pointer_interact_pos() else {
        return;
    };
    let t = theme::current(ctx);
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::unique("drag-ghost"),
    ));
    // Beside the pointer (not under it), so the cursor and the target stay visible.
    let r = Rect::from_min_size(pos + Vec2::new(14.0, 10.0), Vec2::splat(52.0));
    painter.rect_filled(r.translate(Vec2::new(0.0, 4.0)).expand(2.0), theme::RADIUS + 6, egui::Color32::from_black_alpha(60));
    match &*payload {
        DragPayload::Key(idx) => {
            if let Some(cfg) = ed.key(*idx).cloned() {
                let tex = ed
                    .images
                    .get(ctx, &cfg.visual(None), layout.key_size)
                    .0
                    .id();
                painter.image(
                    tex,
                    r,
                    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::from_white_alpha(220),
                );
            }
        }
        DragPayload::Preset(f, i) => {
            if let Some(k) = ed.library.folders.get(*f).and_then(|f| f.items.get(*i)).cloned() {
                let tex = ed.images.get(ctx, &k.visual(None), layout.key_size).0.id();
                painter.image(
                    tex,
                    r,
                    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::from_white_alpha(220),
                );
            }
        }
        DragPayload::Action(id) => {
            let Some(def) = actions::find(id) else { return };
            painter.rect(
                r,
                theme::RADIUS + 4,
                t.muted,
                Stroke::new(1.0, t.ring),
                StrokeKind::Inside,
            );
            painter.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                def.icon,
                fonts::icon_font(24.0),
                t.fg,
            );
        }
    }
    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
}
