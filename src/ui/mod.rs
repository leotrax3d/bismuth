//! Application window.

pub mod components;
pub mod deck;
pub mod editor;
pub mod gallery;
pub mod inspector;
pub mod sidebar;
pub mod titlebar;

use crate::device::{self as dev, DeviceCommand, DeviceEvent, DeviceHandle, DeviceInfo, KeyImage, KeyLayout};
use crate::i18n::{self, Lang, tr};
use crate::theme::{self, Theme, fonts, icons};
use components::{CommandItem, CommandPalette, ToastKind, toast};
use eframe::egui;

/// What the UI knows about the device.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum DeviceStatus {
    #[default]
    Searching,
    Connected(DeviceInfo),
    Busy { model_name: &'static str, elgato_app_running: bool },
    Error(String),
}

pub struct BismuthApp {
    device: DeviceHandle,
    status: DeviceStatus,
    pressed: Vec<bool>,
    brightness: f32,
    show_gallery: bool,
    gallery: gallery::GalleryState,
    palette: CommandPalette,
    editor: editor::Editor,
}

impl BismuthApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        fonts::install(&cc.egui_ctx);
        let dark = cc.egui_ctx.system_theme().is_none_or(|t| t == egui::Theme::Dark);
        theme::apply(&cc.egui_ctx, if dark { Theme::DARK } else { Theme::LIGHT });
        i18n::set_lang(Lang::from_system());
        let ctx = cc.egui_ctx.clone();
        let device = DeviceHandle::spawn(move || ctx.request_repaint());
        Self {
            device,
            status: DeviceStatus::Searching,
            pressed: Vec::new(),
            brightness: 70.0,
            show_gallery: false,
            gallery: gallery::GalleryState::default(),
            palette: CommandPalette::default(),
            editor: editor::Editor::new(default_layout().key_count()),
        }
    }

    fn handle_device_events(&mut self, ctx: &egui::Context) {
        for e in self.device.poll() {
            match e {
                DeviceEvent::Searching => self.status = DeviceStatus::Searching,
                DeviceEvent::Busy { model_name, elgato_app_running } => {
                    self.status = DeviceStatus::Busy { model_name, elgato_app_running }
                }
                DeviceEvent::Connected(info) => {
                    toast(ctx, ToastKind::Success, tr("toast.connected"), format!("{} · {}", info.model_name, info.serial));
                    self.pressed = vec![false; info.layout.key_count()];
                    self.editor.fit(info.layout);
                    self.editor.resync();
                    self.device.send(DeviceCommand::SetBrightness(self.brightness as u8));
                    self.status = DeviceStatus::Connected(info);
                }
                DeviceEvent::Disconnected => {
                    if matches!(self.status, DeviceStatus::Connected(_)) {
                        toast(ctx, ToastKind::Info, tr("toast.disconnected"), "");
                    }
                    self.status = DeviceStatus::Searching;
                    self.pressed.iter_mut().for_each(|p| *p = false);
                }
                DeviceEvent::KeyDown(k) => {
                    if let Some(p) = self.pressed.get_mut(k as usize) {
                        *p = true;
                    }
                    self.on_key_down(k as usize);
                }
                DeviceEvent::KeyUp(k) => {
                    if let Some(p) = self.pressed.get_mut(k as usize) {
                        *p = false;
                    }
                }
                DeviceEvent::Error(msg) => {
                    toast(ctx, ToastKind::Error, tr("device.error"), msg.clone());
                    self.status = DeviceStatus::Error(msg);
                }
            }
        }
    }

    fn layout(&self) -> KeyLayout {
        match &self.status {
            DeviceStatus::Connected(info) => info.layout,
            _ => default_layout(),
        }
    }

    /// Actions that already work in phase 2 (pure UI / device state).
    fn on_key_down(&mut self, k: usize) {
        let Some(cfg) = self.editor.key(k).cloned() else { return };
        let pages = self.editor.current().pages.len();
        let page = self.editor.page;
        match cfg.action.as_str() {
            "nav.next_page" => self.editor.set_page((page + 1) % pages),
            "nav.prev_page" => self.editor.set_page((page + pages - 1) % pages),
            "nav.goto_page" => {
                if let Ok(n) = cfg.param.trim().parse::<usize>() {
                    self.editor.set_page(n.saturating_sub(1));
                }
            }
            "dev.brightness_up" | "dev.brightness_down" => {
                let d = if cfg.action.ends_with("up") { 10.0 } else { -10.0 };
                self.brightness = (self.brightness + d).clamp(0.0, 100.0);
                self.device.send(DeviceCommand::SetBrightness(self.brightness as u8));
            }
            _ => {}
        }
    }

    fn commands(&self) -> Vec<CommandItem> {
        vec![
            CommandItem { id: "theme", label: tr("cmd.toggle_theme").into(), icon: icons::PALETTE, shortcut: None },
            CommandItem { id: "gallery", label: tr("cmd.toggle_gallery").into(), icon: icons::LAYOUT_GRID, shortcut: Some("F12") },
            CommandItem { id: "language", label: tr("cmd.language").into(), icon: icons::LANGUAGES, shortcut: None },
            CommandItem { id: "test_pattern", label: tr("cmd.test_pattern").into(), icon: icons::SPARKLES, shortcut: None },
            CommandItem { id: "reset", label: tr("cmd.reset_device").into(), icon: icons::REFRESH_CW, shortcut: None },
        ]
    }

    fn run_command(&mut self, ctx: &egui::Context, id: &str) {
        match id {
            "theme" => theme::toggle(ctx),
            "gallery" => self.show_gallery = !self.show_gallery,
            "language" => i18n::set_lang(if i18n::lang() == Lang::En { Lang::De } else { Lang::En }),
            "reset" => self.device.send(DeviceCommand::Reset),
            "test_pattern" => {
                if let DeviceStatus::Connected(info) = &self.status {
                    let n = info.layout.key_count();
                    for k in 0..n {
                        let c = theme::shimmer(k as f32 / n as f32);
                        self.device.send(DeviceCommand::SetKeyImage {
                            key: k as u8,
                            image: KeyImage::solid(info.layout.key_size, [c.r(), c.g(), c.b()]),
                        });
                    }
                }
            }
            _ => {}
        }
    }
}

impl eframe::App for BismuthApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_device_events(&ctx);

        if ctx.input(|i| i.key_pressed(egui::Key::F12)) {
            self.show_gallery = !self.show_gallery;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
            self.palette.toggle();
        }

        let t = theme::current(&ctx);
        let bar = egui::Panel::top("titlebar")
            .exact_size(titlebar::HEIGHT)
            .frame(egui::Frame::new().fill(t.bg))
            .show(ui, |ui| titlebar::title_bar(ui, self.show_gallery))
            .inner;
        if bar.toggle_gallery {
            self.show_gallery = !self.show_gallery;
        }

        let layout = self.layout();
        let mut open_palette = false;
        if self.show_gallery {
            egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(t.bg)).show(ui, |ui| {
                open_palette = gallery::gallery(ui, &mut self.gallery);
            });
        } else {
            let line = egui::Stroke::new(1.0, t.border);
            egui::Panel::right("action-sidebar")
                .exact_size(300.0)
                .frame(egui::Frame::new().fill(t.card).stroke(line))
                .show(ui, |ui| sidebar::sidebar(ui, &mut self.editor));
            egui::Panel::bottom("inspector")
                .resizable(true)
                .default_size(240.0)
                .size_range(160.0..=420.0)
                .frame(egui::Frame::new().fill(t.card).stroke(line))
                .show(ui, |ui| inspector::inspector(ui, &mut self.editor, layout));
            egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(t.bg)).show(ui, |ui| {
                if let Some(b) = deck::deck(ui, &mut self.editor, &self.status, layout, &self.pressed, &mut self.brightness) {
                    self.device.send(DeviceCommand::SetBrightness(b));
                }
            });
            deck::drag_ghost(&ctx, &mut self.editor, layout);
            // Delete clears the selected key (unless a text field has focus).
            if ctx.memory(|m| m.focused().is_none())
                && ctx.input(|i| i.key_pressed(egui::Key::Delete))
                && let Some(k) = self.editor.selected
            {
                self.editor.set_key(k, None);
            }
        }
        if matches!(self.status, DeviceStatus::Connected(_)) {
            self.editor.sync_device(&ctx, &self.device, layout);
        }
        if open_palette {
            self.palette.toggle();
        }

        let items = self.commands();
        if let Some(id) = self.palette.show(&ctx, &items) {
            self.run_command(&ctx, id);
        }
        components::toast::show(&ctx);
        titlebar::resize_handles(&ctx);
    }
}

/// Layout used while no device is connected (the first known model).
fn default_layout() -> KeyLayout {
    dev::known_models().first().map(|m| m.layout()).unwrap_or(KeyLayout { rows: 3, cols: 5, key_size: 72 })
}
