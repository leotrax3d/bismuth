//! Installer / uninstaller window: same exe, same design system.
//!
//! Shown when an uninstalled copy starts (release builds), with `--install`, or with
//! `--uninstall` (from "Installed apps").

use super::components::*;
use crate::i18n::{self, Lang, tr};
use crate::platform::install::{self, Installed, Options};
use crate::theme::{self, Theme, fonts, icons};
use crossbeam_channel::{Receiver, unbounded};
use eframe::egui::{self, Align, Layout, Sense, Ui, Vec2, ViewportCommand};
use std::path::PathBuf;

pub enum Mode {
    Install,
    Uninstall,
}

enum Msg {
    Step(&'static str),
    Done(Result<PathBuf, String>),
}

enum Screen {
    Choose,
    Working { step: &'static str, rx: Receiver<Msg> },
    Installed(PathBuf),
    ConfirmUninstall,
    Uninstalled,
    Failed(String),
}

pub struct InstallerApp {
    screen: Screen,
    existing: Option<Installed>,
    opts: Options,
    remove_data: bool,
}

impl InstallerApp {
    pub fn new(cc: &eframe::CreationContext<'_>, mode: Mode) -> Self {
        fonts::install(&cc.egui_ctx);
        i18n::set_lang(Lang::from_system());
        let dark = cc.egui_ctx.system_theme().is_none_or(|t| t == egui::Theme::Dark);
        theme::apply(&cc.egui_ctx, if dark { Theme::DARK } else { Theme::LIGHT });
        let screen = match mode {
            Mode::Install => Screen::Choose,
            Mode::Uninstall => Screen::ConfirmUninstall,
        };
        Self { screen, existing: install::detect(), opts: Options::default(), remove_data: false }
    }

    fn start_install(&mut self, ctx: &egui::Context) {
        let (tx, rx) = unbounded();
        let opts = self.opts.clone();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let report = |s: &'static str| {
                let _ = tx.send(Msg::Step(s));
                ctx2.request_repaint();
            };
            let r = install::install(&opts, &report);
            let _ = tx.send(Msg::Done(r));
            ctx2.request_repaint();
        });
        self.screen = Screen::Working { step: "install.step.stop", rx };
    }
}

/// Small own title bar: drag area, logo, close.
fn header(ui: &mut Ui) {
    let t = theme::current(ui.ctx());
    let rect = ui.max_rect();
    let drag = ui.interact(egui::Rect::from_min_size(rect.min, Vec2::new(rect.width(), 44.0)), ui.scope_id().with("drag"), Sense::click_and_drag());
    if drag.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    ui.horizontal(|ui| {
        ui.set_height(44.0);
        ui.add_space(14.0);
        super::titlebar::logo(ui, 20.0);
        text(ui, tr("installer.window"), 14.0, fonts::Weight::SemiBold, t.fg);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(8.0);
            if ui.add(Button::icon_only(icons::X).variant(ButtonVariant::Ghost).size(ButtonSize::Icon)).clicked() {
                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            }
        });
    });
    separator(ui);
}

fn hero(ui: &mut Ui, title: &str, body: &str) {
    let t = theme::current(ui.ctx());
    ui.vertical_centered(|ui| {
        ui.add_space(20.0);
        super::titlebar::logo(ui, 64.0);
        ui.add_space(12.0);
        text(ui, title, 22.0, fonts::Weight::SemiBold, t.fg);
        ui.add_space(4.0);
        muted(ui, body);
    });
    ui.add_space(20.0);
}

fn option_row(ui: &mut Ui, on: &mut bool, label: &str, hint: &str) {
    let t = theme::current(ui.ctx());
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width() - 56.0);
            let r = text(ui, label, 14.0, fonts::Weight::Medium, t.fg);
            tooltip(r, hint);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(Switch::new(on));
        });
    });
    ui.add_space(6.0);
}

fn primary(ui: &mut Ui, label: &str, ic: &'static str) -> bool {
    let w = ui.available_width();
    ui.add(Button::new(label).icon(ic).min_width(w)).clicked()
}

fn secondary(ui: &mut Ui, label: &str) -> bool {
    let w = ui.available_width();
    ui.add(Button::new(label).variant(ButtonVariant::Ghost).min_width(w)).clicked()
}

impl eframe::App for InstallerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let t = theme::current(&ctx);
        egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(t.bg)).show(ui, |ui| {
            header(ui);
            egui::Frame::new().inner_margin(egui::Margin::symmetric(32, 8)).show(ui, |ui| self.body(ui, &ctx));
        });
        toast::show(&ctx);
    }
}

impl InstallerApp {
    fn body(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let t = theme::current(ctx);
        match &mut self.screen {
            Screen::Choose => {
                match &self.existing {
                    Some(e) if install::newer(install::VERSION, &e.version) => {
                        hero(ui, tr("installer.update"), &format!("{} {} → {}", tr("installer.update.body"), dash(&e.version), install::VERSION));
                    }
                    Some(e) => {
                        hero(ui, tr("installer.installed"), &format!("{} {}", tr("installer.installed.body"), dash(&e.version)));
                    }
                    None => hero(ui, tr("installer.title"), tr("app.tagline")),
                }
                card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    option_row(ui, &mut self.opts.start_menu, tr("installer.start_menu"), tr("installer.start_menu.hint"));
                    option_row(ui, &mut self.opts.desktop, tr("installer.desktop"), tr("installer.desktop.hint"));
                    option_row(ui, &mut self.opts.autostart, tr("settings.autostart"), tr("settings.autostart.hint"));
                    ui.horizontal(|ui| {
                        icon(ui, icons::FOLDER, 14.0, t.muted_fg);
                        text(ui, &install::install_dir().display().to_string(), 12.0, fonts::Weight::Regular, t.muted_fg);
                    });
                });
                ui.add_space(20.0);
                let label = match &self.existing {
                    Some(e) if install::newer(install::VERSION, &e.version) => tr("installer.do_update"),
                    Some(_) => tr("installer.reinstall"),
                    None => tr("installer.install"),
                };
                if primary(ui, label, icons::DOWNLOAD) {
                    self.start_install(ctx);
                    return;
                }
                if let Some(e) = &self.existing {
                    ui.add_space(4.0);
                    if secondary(ui, tr("installer.open_installed")) {
                        match install::launch(&e.exe) {
                            Ok(()) => ctx.send_viewport_cmd(ViewportCommand::Close),
                            Err(err) => self.screen = Screen::Failed(err),
                        }
                        return;
                    }
                }
                ui.add_space(4.0);
                if secondary(ui, tr("installer.portable")) {
                    // Run this copy without installing (a new process: one event loop per process).
                    let me = std::env::current_exe().ok();
                    match me.map(|m| std::process::Command::new(m).arg("--portable").spawn()) {
                        Some(Ok(_)) => ctx.send_viewport_cmd(ViewportCommand::Close),
                        Some(Err(e)) => self.screen = Screen::Failed(e.to_string()),
                        None => {}
                    }
                }
                ui.add_space(8.0);
                ui.vertical_centered(|ui| text(ui, tr("app.disclaimer"), 12.0, fonts::Weight::Regular, t.muted_fg));
            }
            Screen::Working { step, rx } => {
                let mut next = None;
                for m in rx.try_iter() {
                    match m {
                        Msg::Step(s) => *step = s,
                        Msg::Done(Ok(p)) => next = Some(Screen::Installed(p)),
                        Msg::Done(Err(e)) => next = Some(Screen::Failed(e)),
                    }
                }
                hero(ui, tr("installer.working"), tr(step));
                ui.vertical_centered(|ui| {
                    ui.add(egui::Spinner::new().size(24.0).color(t.muted_fg));
                });
                if let Some(n) = next {
                    self.screen = n;
                }
            }
            Screen::Installed(exe) => {
                hero(ui, tr("installer.done"), tr("installer.done.body"));
                let exe = exe.clone();
                if primary(ui, tr("installer.launch"), icons::PLAY) {
                    match install::launch(&exe) {
                        Ok(()) => ctx.send_viewport_cmd(ViewportCommand::Close),
                        Err(e) => self.screen = Screen::Failed(e),
                    }
                    return;
                }
                ui.add_space(4.0);
                if secondary(ui, tr("titlebar.close")) {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Screen::ConfirmUninstall => {
                hero(ui, tr("installer.uninstall"), tr("installer.uninstall.body"));
                card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    option_row(ui, &mut self.remove_data, tr("installer.remove_data"), tr("installer.remove_data.hint"));
                });
                ui.add_space(20.0);
                let w = ui.available_width();
                if ui.add(Button::new(tr("installer.uninstall")).icon(icons::TRASH_2).variant(ButtonVariant::Destructive).min_width(w)).clicked() {
                    self.screen = match install::uninstall(self.remove_data) {
                        Ok(()) => Screen::Uninstalled,
                        Err(e) => Screen::Failed(e),
                    };
                    return;
                }
                ui.add_space(4.0);
                if secondary(ui, tr("button.cancel")) {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Screen::Uninstalled => {
                hero(ui, tr("installer.uninstalled"), tr("installer.uninstalled.body"));
                if primary(ui, tr("titlebar.close"), icons::CHECK) {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Screen::Failed(msg) => {
                hero(ui, tr("installer.failed"), tr("installer.failed.body"));
                egui::Frame::new()
                    .stroke(egui::Stroke::new(1.0, t.destructive))
                    .corner_radius(theme::RADIUS)
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        text(ui, msg, 12.0, fonts::Weight::Regular, t.destructive);
                    });
                ui.add_space(16.0);
                if primary(ui, tr("installer.retry"), icons::REFRESH_CW) {
                    self.screen = Screen::Choose;
                }
            }
        }
    }
}

fn dash(v: &str) -> &str {
    if v.is_empty() { "?" } else { v }
}
