//! Custom title bar (window decorations are off) plus edge resize handles.

use super::components::{Button, ButtonSize, ButtonVariant, paint_icon, tooltip};
use crate::i18n::tr;
use crate::theme::{self, fonts, icons};
use eframe::egui::{self, Color32, CursorIcon, ResizeDirection, Sense, Ui, Vec2, ViewportCommand};

pub const HEIGHT: f32 = 44.0;

#[derive(Debug, Default, Clone, Copy)]
pub struct TitleBarActions {
    pub toggle_gallery: bool,
    pub open_settings: bool,
}

/// The Bismuth logo (same artwork as the window icon), cached as a texture.
pub fn logo(ui: &mut Ui, size: f32) {
    let tex = ui
        .ctx()
        .data_mut(|d| d.get_temp::<egui::TextureHandle>(egui::Id::unique("bismuth.logo")))
        .unwrap_or_else(|| {
            let px = 64;
            let img = egui::ColorImage::from_rgba_unmultiplied(
                [px, px],
                &theme::app_icon::rgba(px as u32),
            );
            let tex = ui
                .ctx()
                .load_texture("bismuth-logo", img, egui::TextureOptions::LINEAR);
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::unique("bismuth.logo"), tex.clone()));
            tex
        });
    ui.add(egui::Image::new(&tex).fit_to_exact_size(Vec2::splat(size)));
}

pub fn title_bar(ui: &mut Ui, gallery_open: bool) -> TitleBarActions {
    let mut actions = TitleBarActions::default();
    let t = theme::current(ui.ctx());
    let rect = ui.max_rect();
    // Background drag area first so buttons on top receive clicks.
    let drag = ui.interact(
        rect,
        ui.scope_id().with("titlebar.drag"),
        Sense::click_and_drag(),
    );
    if drag.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    if drag.double_clicked() {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
    ui.painter().line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        egui::Stroke::new(1.0, t.border),
    );

    ui.horizontal_centered(|ui| {
        ui.add_space(14.0);
        logo(ui, 20.0);
        ui.add_space(2.0);
        super::components::text(ui, tr("app.name"), 14.0, fonts::Weight::SemiBold, t.fg);

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            // Window controls
            let close = window_button(ui, icons::X, true);
            if tooltip(close, tr("titlebar.close")).clicked() {
                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            }
            let (icon, label) = if maximized {
                (icons::COPY, "titlebar.restore")
            } else {
                (icons::SQUARE, "titlebar.maximize")
            };
            if tooltip(window_button(ui, icon, false), tr(label)).clicked() {
                ui.ctx()
                    .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
            }
            if tooltip(
                window_button(ui, icons::MINUS, false),
                tr("titlebar.minimize"),
            )
            .clicked()
            {
                ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
            }
            ui.add_space(8.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            let theme_icon = if t.is_dark() { icons::SUN } else { icons::MOON };
            let b = ui.add(
                Button::icon_only(theme_icon)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Icon),
            );
            if tooltip(b, tr("titlebar.theme")).clicked() {
                theme::toggle(ui.ctx());
            }
            if super::DEV_TOOLS {
                let b = ui.add(
                    Button::icon_only(icons::LAYOUT_GRID)
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Icon)
                        .active(gallery_open),
                );
                if tooltip(b, tr("titlebar.gallery")).clicked() {
                    actions.toggle_gallery = true;
                }
            }
            let b = ui.add(
                Button::icon_only(icons::SETTINGS)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Icon),
            );
            if tooltip(b, tr("settings.title")).clicked() {
                actions.open_settings = true;
            }
        });
    });
    actions
}

fn window_button(ui: &mut Ui, icon: &str, is_close: bool) -> egui::Response {
    let t = theme::current(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(46.0, HEIGHT - 1.0), Sense::click());
    let h = theme::anim(ui.ctx(), resp.id, resp.hovered());
    let hover_bg = if is_close {
        Color32::from_rgb(0xE8, 0x11, 0x23)
    } else {
        t.accent
    };
    ui.painter()
        .rect_filled(rect, 0, theme::lerp(Color32::TRANSPARENT, hover_bg, h));
    let fg = if is_close {
        theme::lerp(t.muted_fg, Color32::WHITE, h)
    } else {
        theme::lerp(t.muted_fg, t.fg, h)
    };
    paint_icon(ui, rect, icon, 15.0, fg);
    resp
}

/// Invisible resize borders for the undecorated window.
pub fn resize_handles(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let r = ctx.content_rect();
    let m = 5.0;
    let (l, rt, tp, b) = (
        pos.x - r.left() < m,
        r.right() - pos.x < m,
        pos.y - r.top() < m,
        r.bottom() - pos.y < m,
    );
    let dir = match (l, rt, tp, b) {
        (true, _, true, _) => Some((ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest)),
        (_, true, true, _) => Some((ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast)),
        (true, _, _, true) => Some((ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest)),
        (_, true, _, true) => Some((ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast)),
        (true, ..) => Some((ResizeDirection::West, CursorIcon::ResizeWest)),
        (_, true, ..) => Some((ResizeDirection::East, CursorIcon::ResizeEast)),
        (_, _, true, _) => Some((ResizeDirection::North, CursorIcon::ResizeNorth)),
        (.., true) => Some((ResizeDirection::South, CursorIcon::ResizeSouth)),
        _ => None,
    };
    if let Some((dir, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}
