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
            // The explanation lives in a tooltip, the row stays one line.
            let r = text(ui, label, 14.0, fonts::Weight::Medium, t.fg);
            if !hint.is_empty() {
                tooltip(r, hint);
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
    });
    ui.add_space(8.0);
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

/// Returns the name of a backup the user chose to restore.
pub fn settings_dialog(ctx: &egui::Context, open: &mut bool, s: &mut Settings) -> Option<String> {
    let mut restore = None;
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
            row(ui, tr("settings.deck_anim"), tr("settings.deck_anim.hint"), |ui| {
                ui.add(Switch::new(&mut s.deck_animations));
            });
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

            section(ui, tr("settings.backups"));
            let backups = backups();
            if backups.is_empty() {
                let t = crate::theme::current(ui.ctx());
                text(ui, tr("settings.backups.none"), 13.0, fonts::Weight::Regular, t.muted_fg);
            }
            for b in backups.iter().take(5) {
                let label = format!("{}  ·  {} {}", b.name, b.profiles, tr("settings.backups.profiles"));
                row(ui, &label, "", |ui| {
                    if ui
                        .add(Button::new(tr("settings.backups.restore")).variant(ButtonVariant::Outline).size(ButtonSize::Sm))
                        .clicked()
                    {
                        restore = Some(b.name.clone());
                    }
                });
            }
        });
    restore
}

/// Backup list, re-read at most every few seconds while the dialog is open.
fn backups() -> Vec<crate::profile::backup::Backup> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static C: Mutex<Option<(Instant, Vec<crate::profile::backup::Backup>)>> = Mutex::new(None);
    let mut c = C.lock().unwrap_or_else(|e| e.into_inner());
    if c.as_ref().is_none_or(|(t, _)| t.elapsed() > Duration::from_secs(3)) {
        *c = Some((Instant::now(), crate::profile::backup::list()));
    }
    c.as_ref().map(|(_, l)| l.clone()).unwrap_or_default()
}

fn section(ui: &mut Ui, title: &str) {
    let t = crate::theme::current(ui.ctx());
    text(ui, title, 12.0, fonts::Weight::SemiBold, t.muted_fg);
    ui.add_space(4.0);
    separator(ui);
    ui.add_space(10.0);
}
