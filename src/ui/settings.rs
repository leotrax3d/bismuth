//! Settings dialog: theme, language, brightness, screensaver, autostart, tray, auto profile switch.

use super::components::*;
use crate::i18n::tr;
use crate::profile::settings::{LangPref, SCREENSAVER_CHOICES, Settings, ThemePref};
use crate::theme::fonts;
use eframe::egui::{self, Ui};

const THEMES: [ThemePref; 3] = [ThemePref::System, ThemePref::Dark, ThemePref::Light];
const LANGS: [LangPref; 3] = [LangPref::System, LangPref::En, LangPref::De];

fn row(ui: &mut Ui, label: &str, hint: &str, add: impl FnOnce(&mut Ui)) {
    let t = crate::theme::current(ui.ctx());
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(220.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            text(ui, label, 14.0, fonts::Weight::Medium, t.fg);
            if !hint.is_empty() {
                text(ui, hint, 12.0, fonts::Weight::Regular, t.muted_fg);
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
    });
    ui.add_space(12.0);
}

fn select<T: Copy + PartialEq>(
    ui: &mut Ui,
    id: &str,
    value: &mut T,
    choices: &[T],
    labels: &[&str],
) {
    let mut i = choices.iter().position(|c| c == value).unwrap_or(0);
    if ui
        .add(Select::new(id.to_owned(), &mut i, labels).width(180.0))
        .changed()
    {
        *value = choices[i];
    }
}

pub fn settings_dialog(ctx: &egui::Context, open: &mut bool, s: &mut Settings) {
    Dialog::new("settings", tr("settings.title"))
        .description(tr("settings.description"))
        .width(520.0)
        .show(ctx, open, |ui, _| {
            ui.add_space(8.0);
            section(ui, tr("settings.appearance"));
            row(ui, tr("settings.theme"), "", |ui| {
                select(
                    ui,
                    "set-theme",
                    &mut s.theme,
                    &THEMES,
                    &[
                        tr("settings.system"),
                        tr("settings.dark"),
                        tr("settings.light"),
                    ],
                );
            });
            row(ui, tr("settings.language"), "", |ui| {
                select(
                    ui,
                    "set-lang",
                    &mut s.language,
                    &LANGS,
                    &[tr("settings.system"), "English", "Deutsch"],
                );
            });

            section(ui, tr("settings.device"));
            row(ui, tr("device.brightness"), "", |ui| {
                let mut b = s.brightness as f32;
                ui.label(format!("{b:.0}%"));
                if ui
                    .add(Slider::new(&mut b, 0.0..=100.0).step(5.0).width(160.0))
                    .changed()
                {
                    s.brightness = b as u8;
                }
            });
            row(
                ui,
                tr("settings.screensaver"),
                tr("settings.screensaver.hint"),
                |ui| {
                    let labels: Vec<String> = SCREENSAVER_CHOICES
                        .iter()
                        .map(|m| {
                            if *m == 0 {
                                tr("settings.never").to_owned()
                            } else {
                                format!("{m} {}", tr("settings.minutes"))
                            }
                        })
                        .collect();
                    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                    select(
                        ui,
                        "set-saver",
                        &mut s.screensaver_minutes,
                        &SCREENSAVER_CHOICES,
                        &refs,
                    );
                },
            );

            section(ui, tr("settings.behavior"));
            row(
                ui,
                tr("settings.autostart"),
                tr("settings.autostart.hint"),
                |ui| {
                    ui.add(Switch::new(&mut s.autostart));
                },
            );
            row(ui, tr("settings.tray"), tr("settings.tray.hint"), |ui| {
                ui.add(Switch::new(&mut s.close_to_tray));
            });
            row(
                ui,
                tr("settings.auto_switch"),
                tr("settings.auto_switch.hint"),
                |ui| {
                    ui.add(Switch::new(&mut s.auto_switch));
                },
            );
        });
}

fn section(ui: &mut Ui, title: &str) {
    let t = crate::theme::current(ui.ctx());
    text(ui, title, 12.0, fonts::Weight::SemiBold, t.muted_fg);
    ui.add_space(4.0);
    separator(ui);
    ui.add_space(10.0);
}
