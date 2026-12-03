//! Inspector for the selected key (below the grid).

use super::components::*;
use super::editor::Editor;
use crate::actions;
use crate::device::KeyLayout;
use crate::i18n::tr;
use crate::theme::{self, fonts, icons};
use eframe::egui::{self, Align, Layout, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

/// Icons offered in the inspector's icon picker.
const ICON_CHOICES: &[&str] = &[
    icons::PLAY, icons::PAUSE, icons::SKIP_FORWARD, icons::SKIP_BACK, icons::VOLUME_2, icons::VOLUME_X, icons::MIC, icons::MIC_OFF,
    icons::CAMERA, icons::MONITOR, icons::GLOBE, icons::APP_WINDOW, icons::TERMINAL, icons::KEYBOARD, icons::TYPE, icons::FOLDER,
    icons::HOUSE, icons::LAYERS, icons::ARROW_LEFT, icons::ARROW_RIGHT, icons::CLOCK, icons::CPU, icons::MUSIC, icons::SPARKLES,
    icons::SUN, icons::MOON, icons::POWER, icons::LOCK, icons::BELL, icons::USER, icons::GEM, icons::SETTINGS,
];

pub fn inspector(ui: &mut Ui, ed: &mut Editor, layout: KeyLayout) {
    let t = theme::current(ui.ctx());
    let ctx = ui.ctx().clone();
    egui::Frame::new().inner_margin(egui::Margin::symmetric(24, 16)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let Some(idx) = ed.selected else {
            empty(ui, icons::MOUSE_POINTER_CLICK, tr("inspector.none"), tr("inspector.none.hint"));
            return;
        };
        let Some(cfg) = ed.key(idx).cloned() else {
            empty(ui, icons::SQUARE_DASHED, tr("inspector.empty"), tr("inspector.empty.hint"));
            return;
        };
        let def = actions::find(&cfg.action);
        let (r, c) = layout.position(idx as u8);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            // Preview: exactly the image the device shows.
            let tex = ed.images.get(&ctx, &cfg.visual(), layout.key_size).0.id();
            let (pr, _) = ui.allocate_exact_size(Vec2::splat(96.0), Sense::hover());
            egui::Image::new((tex, pr.size())).corner_radius(14.0).paint_at(ui, pr);
            ui.painter().rect_stroke(pr, 14.0, Stroke::new(1.0, t.border), StrokeKind::Inside);

            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    if let Some(d) = def {
                        icon(ui, d.icon, 16.0, t.fg);
                    }
                    text(ui, def.map_or(cfg.action.as_str(), |d| d.name()), 16.0, fonts::Weight::SemiBold, t.fg);
                    if let Some(d) = def {
                        ui.add(Badge::new(d.category.name()).variant(BadgeVariant::Secondary));
                    }
                    ui.add(Badge::new(&format!("{} {} · {} {}", tr("inspector.row"), r + 1, tr("inspector.col"), c + 1)).variant(BadgeVariant::Outline));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(Button::new(tr("key.clear")).icon(icons::TRASH_2).variant(ButtonVariant::Outline).size(ButtonSize::Sm)).clicked() {
                            ed.set_key(idx, None);
                        }
                    });
                });
                ui.add_space(12.0);
                let Some(k) = ed.selected_mut() else { return };
                egui::Grid::new("inspector-fields").num_columns(2).spacing([16.0, 10.0]).min_col_width(96.0).show(ui, |ui| {
                    muted(ui, tr("inspector.title"));
                    ui.add(Input::new(&mut k.title).placeholder(tr("inspector.title.placeholder")).width(280.0).id_salt("insp-title"));
                    ui.end_row();

                    if let Some(p) = def.and_then(|d| d.param) {
                        muted(ui, p.label());
                        ui.add(Input::new(&mut k.param).placeholder(p.placeholder()).width(280.0).id_salt("insp-param"));
                        ui.end_row();
                    }

                    muted(ui, tr("inspector.colors"));
                    ui.horizontal(|ui| {
                        ui.color_edit_button_srgb(&mut k.background);
                        muted(ui, tr("inspector.background"));
                        ui.add_space(12.0);
                        ui.color_edit_button_srgb(&mut k.foreground);
                        muted(ui, tr("inspector.foreground"));
                    });
                    ui.end_row();

                    muted(ui, tr("inspector.icon"));
                    icon_picker(ui, &mut k.icon);
                    ui.end_row();
                });
            });
        });
    });
}

fn empty(ui: &mut Ui, ic: &str, title: &str, hint: &str) {
    let t = theme::current(ui.ctx());
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        icon(ui, ic, 20.0, t.muted_fg);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            text(ui, title, 14.0, fonts::Weight::Medium, t.fg);
            muted(ui, hint);
        });
    });
}

fn icon_picker(ui: &mut Ui, current: &mut String) {
    let t = theme::current(ui.ctx());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        ui.set_max_width(16.0 * 32.0);
        for (i, ic) in std::iter::once("").chain(ICON_CHOICES.iter().copied()).enumerate() {
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
            let active = current.as_str() == ic;
            let h = theme::anim(ui.ctx(), resp.id.with("h"), resp.hovered());
            ui.painter().rect_filled(r, 6.0, theme::lerp(egui::Color32::TRANSPARENT, t.accent, h.max(if active { 1.0 } else { 0.0 })));
            if active {
                theme::shimmer_stroke(ui, r.shrink(0.5), 6.0, 1.0, 0.9, false);
            }
            if ic.is_empty() {
                paint_icon(ui, Rect::from_center_size(r.center(), Vec2::splat(14.0)), icons::X, 14.0, t.muted_fg);
            } else {
                paint_icon(ui, Rect::from_center_size(r.center(), Vec2::splat(16.0)), ic, 16.0, t.fg);
            }
            let resp = if i == 0 { tooltip(resp, tr("inspector.no_icon")) } else { resp };
            if resp.clicked() {
                *current = ic.to_owned();
            }
        }
    });
}
