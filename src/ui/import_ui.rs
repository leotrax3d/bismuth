//! Elgato import: pick profiles, import, then show the report.

use super::components::*;
use super::editor::Editor;
use crate::device::KeyLayout;
use crate::i18n::tr;
use crate::import::{self, Entry, Found, Report};
use crate::theme::{self, fonts, icons};
use eframe::egui::{self, Align, Layout, Ui};

#[derive(Default)]
pub struct ImportUi {
    pick_open: bool,
    found: Vec<Found>,
    checked: Vec<bool>,
    report_open: bool,
    report: Report,
}

impl ImportUi {
    /// Offer these profiles for import (MK.2 profiles are pre-selected).
    pub fn offer(&mut self, found: Vec<Found>) {
        self.checked = found.iter().map(Found::is_mk2).collect();
        if !self.checked.iter().any(|c| *c) {
            self.checked.iter_mut().for_each(|c| *c = true);
        }
        self.found = found;
        self.pick_open = true;
    }

    pub fn offer_installed(&mut self) {
        self.offer(import::scan_installed());
    }

    pub fn show(&mut self, ctx: &egui::Context, ed: &mut Editor, layout: KeyLayout) {
        let mut go = false;
        let mut open = self.pick_open;
        Dialog::new("elgato-import", tr("import.title")).description(tr("import.description")).width(520.0).show(ctx, &mut open, |ui, open| {
            if self.found.is_empty() {
                empty_state(ui, icons::FOLDER_OPEN, tr("import.none"), tr("import.none.hint"));
                return;
            }
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for (f, on) in self.found.iter().zip(self.checked.iter_mut()) {
                    ui.horizontal(|ui| {
                        ui.add(Switch::new(on));
                        ui.label(&f.name);
                        let model = if f.is_mk2() { "MK.2".to_owned() } else { f.model.clone() };
                        ui.add(Badge::new(&model).variant(if f.is_mk2() { BadgeVariant::Secondary } else { BadgeVariant::Outline }));
                        muted(ui, &format!("{} {}", f.pages, tr("import.pages")));
                    });
                    ui.add_space(4.0);
                }
            });
            ui.add_space(16.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let n = self.checked.iter().filter(|c| **c).count();
                if ui.add(Button::new(&format!("{} ({n})", tr("import.go"))).icon(icons::DOWNLOAD).enabled(n > 0)).clicked() {
                    go = true;
                    *open = false;
                }
                if ui.add(Button::new(tr("button.cancel")).variant(ButtonVariant::Outline)).clicked() {
                    *open = false;
                }
            });
        });
        self.pick_open = open;

        if go {
            let chosen: Vec<Found> = self.found.iter().zip(&self.checked).filter(|(_, c)| **c).map(|(f, _)| f.clone()).collect();
            let (profiles, report) = import::import(&chosen, layout, &crate::profile::store::icons_dir());
            let n = profiles.len();
            for p in profiles {
                ed.profiles.push(p);
            }
            if n > 0 {
                ed.set_profile(ed.profiles.len() - n);
                toast(ctx, ToastKind::Success, tr("toast.imported"), format!("{n} {}", tr("import.profiles")));
            }
            self.report = report;
            self.report_open = true;
        }

        let mut open = self.report_open;
        Dialog::new("elgato-report", tr("import.report")).description(tr("import.report.description")).width(560.0).show(ctx, &mut open, |ui, open| {
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| report_body(ui, &self.report));
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(Button::new(tr("button.done"))).clicked() {
                    *open = false;
                }
            });
        });
        self.report_open = open;
    }
}

fn report_body(ui: &mut Ui, r: &Report) {
    let t = theme::current(ui.ctx());
    for e in &r.errors {
        ui.horizontal(|ui| {
            icon(ui, icons::CIRCLE_ALERT, 16.0, t.destructive);
            text(ui, e, 14.0, fonts::Weight::Regular, t.destructive);
        });
    }
    for p in &r.profiles {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let ok = p.placeholders.is_empty() && p.skipped.is_empty();
            icon(ui, if ok { icons::CIRCLE_CHECK } else { icons::TRIANGLE_ALERT }, 16.0, if ok { t.fg } else { t.muted_fg });
            text(ui, &p.name, 14.0, fonts::Weight::SemiBold, t.fg);
            muted(ui, &format!("{} {}", p.keys, tr("import.keys")));
        });
        list(ui, tr("import.placeholders"), &p.placeholders);
        list(ui, tr("import.approximated"), &p.approximated);
        list(ui, tr("import.skipped"), &p.skipped);
        ui.add_space(4.0);
        separator(ui);
    }
}

fn list(ui: &mut Ui, title: &str, items: &[Entry]) {
    if items.is_empty() {
        return;
    }
    let t = theme::current(ui.ctx());
    egui::CollapsingHeader::new(format!("{title} ({})", items.len())).id_salt(ui.next_auto_id()).show(ui, |ui| {
        for e in items {
            ui.horizontal_wrapped(|ui| {
                text(ui, &e.place, 12.0, fonts::Weight::Medium, t.muted_fg);
                text(ui, &e.what, 12.0, fonts::Weight::Regular, t.fg);
            });
        }
    });
}

/// Centered icon, title and hint (shared empty/error state).
pub fn empty_state(ui: &mut Ui, ic: &str, title: &str, hint: &str) {
    let t = theme::current(ui.ctx());
    ui.vertical_centered(|ui| {
        ui.add_space(16.0);
        icon(ui, ic, 28.0, t.muted_fg);
        ui.add_space(8.0);
        text(ui, title, 14.0, fonts::Weight::Medium, t.fg);
        muted(ui, hint);
        ui.add_space(16.0);
    });
}
