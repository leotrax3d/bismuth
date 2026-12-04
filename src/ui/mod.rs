//! Application window.

pub mod components;
pub mod deck;
pub mod editor;
pub mod gallery;

/// Developer tools (component gallery) exist only in debug builds.
pub const DEV_TOOLS: bool = cfg!(debug_assertions);
pub mod deck_anim;
pub mod history;
pub mod import_ui;
pub mod installer;
pub mod inspector;
pub mod settings;
pub mod sidebar;
pub mod titlebar;

use crate::actions::{self, Effect, live::Live};
use crate::device::Claims;
use crate::device::{
    self as dev, DeviceCommand, DeviceEvent, DeviceHandle, DeviceInfo, KeyImage, KeyLayout,
};
use crate::i18n::{self, Lang, tr};
use crate::platform::{
    self, Executor,
    tray::{Tray, TrayEvent},
};
use crate::profile::settings::{LangPref, Settings, ThemePref};
use crate::profile::store::{self, Autosave};
use crate::theme::{self, Theme, fonts, icons};
use components::{CommandItem, CommandPalette, ToastKind, toast};
use crossbeam_channel::Receiver;
use editor::FileTarget;
use eframe::egui;
use std::time::{Duration, Instant};

/// What the UI knows about the device.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum DeviceStatus {
    #[default]
    Searching,
    Connected(DeviceInfo),
    Busy {
        model_name: &'static str,
        elgato_app_running: bool,
    },
    Error(String),
}

/// One device thread and what belongs to its deck.
struct Slot {
    handle: DeviceHandle,
    status: DeviceStatus,
    pressed: Vec<bool>,
    /// Keys with a hold action wait for release (short press) or the hold threshold.
    down_at: Vec<Option<Instant>>,
    /// The deck's view while another device is being edited.
    view: editor::View,
}

impl Slot {
    fn new(claims: &Claims, ctx: &egui::Context) -> Self {
        let ctx = ctx.clone();
        Self {
            handle: DeviceHandle::spawn_shared(claims.clone(), move || ctx.request_repaint()),
            status: DeviceStatus::Searching,
            pressed: Vec::new(),
            down_at: Vec::new(),
            view: Default::default(),
        }
    }
    fn connected(&self) -> bool {
        matches!(self.status, DeviceStatus::Connected(_))
    }
}

pub struct BismuthApp {
    /// Every connected deck, plus one thread looking for the next.
    devices: Vec<Slot>,
    /// The deck being edited.
    active: usize,
    claims: Claims,
    /// Slider value (mirrors `settings.brightness`).
    brightness: f32,
    show_gallery: bool,
    gallery: gallery::GalleryState,
    palette: CommandPalette,
    editor: editor::Editor,
    settings: Settings,
    saved_settings: Settings,
    settings_open: bool,
    autosave: Autosave,
    last_save: Instant,
    executor: Executor,
    live: Live,
    plugins: crate::actions::plugins::Poller,
    focus: Receiver<String>,
    own_exe: String,
    /// Profile to return to when the focused app no longer matches an auto profile.
    auto_base: Option<String>,
    tray: Option<Tray>,
    quitting: bool,
    last_activity: Instant,
    screen_off: bool,
    /// Whether the theme in use is dark (to notice the title bar toggle).
    applied_dark: bool,
    history: history::History,
    shortcuts_open: bool,
    import_ui: import_ui::ImportUi,
}

impl BismuthApp {
    pub fn new(cc: &eframe::CreationContext<'_>, start_hidden: bool) -> Self {
        fonts::install(&cc.egui_ctx);
        let settings = Settings::load();
        let ctx = cc.egui_ctx.clone();
        apply_language(settings.language);
        let applied_dark = apply_theme(&ctx, settings.theme);

        let wake = |ctx: &egui::Context| {
            let ctx = ctx.clone();
            move || ctx.request_repaint()
        };
        let claims = Claims::default();
        let devices = vec![Slot::new(&claims, &ctx)];
        // Daily backup, checked once an hour.
        let _ = std::thread::Builder::new().name("bismuth-backup".into()).spawn(|| loop {
            crate::profile::backup::daily();
            std::thread::sleep(std::time::Duration::from_secs(3600));
        });
        let profiles = store::load_all();
        let autosave = Autosave::new(&profiles);
        let mut editor = editor::Editor::new(profiles, default_layout().key_count());
        editor.fit(default_layout());
        editor.library = crate::profile::library::Library::load();
        if let Some(i) = editor.profile_by_id(&settings.last_profile) {
            editor.set_profile(i);
        }
        // Debug builds: preselect a key (screenshots without clicking).
        #[cfg(debug_assertions)]
        if let Some(k) = std::env::var("BISMUTH_SELECT").ok().and_then(|v| v.parse().ok()) {
            editor.selected = Some(k);
        }
        let history = history::History::new(&editor.profiles, editor.profile, editor.page);
        let tray = match Tray::new(tr("tray.show"), tr("tray.quit"), wake(&ctx)) {
            Ok(t) => Some(t),
            Err(e) => {
                log::warn!("tray icon unavailable: {e}");
                None
            }
        };
        if start_hidden && tray.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        }
        Self {
            devices,
            active: 0,
            claims,
            brightness: settings.brightness as f32,
            show_gallery: false,
            gallery: gallery::GalleryState::default(),
            palette: CommandPalette::default(),
            editor,
            saved_settings: settings.clone(),
            settings,
            settings_open: false,
            autosave,
            last_save: Instant::now(),
            executor: Executor::spawn(wake(&ctx)),
            live: Live::spawn(wake(&ctx)),
            plugins: crate::actions::plugins::Poller::spawn(wake(&ctx)),
            focus: platform::watch_active_app(wake(&ctx)),
            own_exe: platform::own_exe_name(),
            auto_base: None,
            tray,
            quitting: false,
            last_activity: Instant::now(),
            screen_off: false,
            applied_dark,
            history,
            import_ui: import_ui::ImportUi::default(),
            shortcuts_open: false,
        }
    }

    /// Run `f` with deck `i`'s view loaded into the editor.
    fn with_slot<R>(&mut self, i: usize, f: impl FnOnce(&mut Self) -> R) -> R {
        if i == self.active {
            return f(self);
        }
        let mut v = std::mem::take(&mut self.devices[i].view);
        self.editor.swap_view(&mut v);
        let r = f(self);
        self.editor.swap_view(&mut v);
        self.devices[i].view = v;
        r
    }

    /// Edit another deck.
    fn activate(&mut self, i: usize) {
        if i == self.active || i >= self.devices.len() {
            return;
        }
        let a = self.active;
        self.editor.swap_view(&mut self.devices[a].view);
        self.editor.swap_view(&mut self.devices[i].view);
        self.active = i;
        self.editor.selected = None;
    }

    fn handle_device_events(&mut self, ctx: &egui::Context) {
        for i in 0..self.devices.len() {
            let events = self.devices[i].handle.poll();
            if !events.is_empty() {
                self.with_slot(i, |app| {
                    for e in events {
                        app.device_event(ctx, i, e);
                    }
                });
            }
        }
        // Keep exactly one thread searching for further decks; drop idle extras.
        let searching: Vec<usize> = (0..self.devices.len()).filter(|&i| !self.devices[i].connected()).collect();
        if searching.is_empty() {
            self.devices.push(Slot::new(&self.claims, ctx));
        } else {
            for &i in searching.iter().skip(1).rev() {
                if i != self.active {
                    self.devices.remove(i);
                    if self.active > i {
                        self.active -= 1;
                    }
                }
            }
        }
        // Prefer showing a connected deck.
        if !self.devices[self.active].connected()
            && let Some(i) = self.devices.iter().position(Slot::connected)
        {
            self.activate(i);
        }
    }

    fn device_event(&mut self, ctx: &egui::Context, i: usize, e: DeviceEvent) {
        let slot = &mut self.devices[i];
        match e {
            DeviceEvent::Searching => slot.status = DeviceStatus::Searching,
            DeviceEvent::Busy { model_name, elgato_app_running } => {
                slot.status = DeviceStatus::Busy { model_name, elgato_app_running }
            }
            DeviceEvent::Connected(info) => {
                toast(ctx, ToastKind::Success, tr("toast.connected"), format!("{} · {}", info.model_name, info.serial));
                slot.pressed = vec![false; info.layout.key_count()];
                slot.down_at = vec![None; info.layout.key_count()];
                slot.handle.send(DeviceCommand::SetBrightness(self.settings.brightness));
                slot.status = DeviceStatus::Connected(info.clone());
                self.editor.fit(info.layout);
                self.editor.resync();
                self.editor.deck_anim.intro();
                self.screen_off = false;
                self.last_activity = Instant::now();
            }
            DeviceEvent::Disconnected => {
                if slot.connected() {
                    toast(ctx, ToastKind::Info, tr("toast.disconnected"), "");
                }
                slot.status = DeviceStatus::Searching;
                slot.pressed.iter_mut().for_each(|p| *p = false);
            }
            DeviceEvent::KeyDown(k) => {
                let k = k as usize;
                if let Some(p) = slot.pressed.get_mut(k) {
                    *p = true;
                }
                self.last_activity = Instant::now();
                if self.screen_off {
                    // The first press only wakes the decks.
                    self.wake_screen();
                } else if self.editor.key(k).and_then(actions::hold).is_some() {
                    if let Some(d) = self.devices[i].down_at.get_mut(k) {
                        *d = Some(Instant::now());
                    }
                } else {
                    self.press(ctx, k);
                }
            }
            DeviceEvent::KeyUp(k) => {
                let k = k as usize;
                if let Some(p) = slot.pressed.get_mut(k) {
                    *p = false;
                }
                // Released before the hold threshold: a normal press.
                if slot.down_at.get_mut(k).and_then(Option::take).is_some() {
                    self.press(ctx, k);
                }
            }
            DeviceEvent::Error(msg) => {
                toast(ctx, ToastKind::Error, tr("device.error"), msg.clone());
                slot.status = DeviceStatus::Error(msg);
            }
        }
    }

    /// Send a command to every deck.
    fn broadcast(&self, cmd: DeviceCommand) {
        for d in self.devices.iter().filter(|d| d.connected()) {
            d.handle.send(cmd.clone());
        }
    }

    fn layout(&self) -> KeyLayout {
        match &self.devices[self.active].status {
            DeviceStatus::Connected(info) => info.layout,
            _ => default_layout(),
        }
    }

    /// A key was pressed (on the device, or "run" in the UI).
    fn press(&mut self, ctx: &egui::Context, k: usize) {
        let Some(cfg) = self.editor.key(k).cloned() else {
            return;
        };
        self.apply(ctx, k, actions::press(&cfg));
    }

    /// Run hold actions of keys held past the threshold.
    fn check_holds(&mut self, ctx: &egui::Context) {
        let hold = Duration::from_millis(actions::HOLD_MS);
        for i in 0..self.devices.len() {
            for k in 0..self.devices[i].down_at.len() {
                match self.devices[i].down_at[k] {
                    Some(t) if t.elapsed() >= hold => {
                        self.devices[i].down_at[k] = None;
                        self.with_slot(i, |app| {
                            if let Some(effects) = app.editor.key(k).and_then(actions::hold) {
                                app.apply(ctx, k, effects);
                            }
                        });
                    }
                    Some(t) => ctx.request_repaint_after(hold.saturating_sub(t.elapsed())),
                    None => {}
                }
            }
        }
    }

    fn apply(&mut self, ctx: &egui::Context, k: usize, effects: Vec<Effect>) {
        let (profile, page) = (self.editor.profile, self.editor.page);
        let now = chrono::Utc::now().timestamp_millis();
        for effect in effects {
            match effect {
                Effect::FirstPage => self.editor.goto_tab(0),
                Effect::NextProfile => {
                    let vis = self.editor.visible();
                    let at = vis.iter().position(|&p| p == self.editor.profile).unwrap_or(0);
                    self.auto_base = None;
                    if let Some(&next) = vis.get((at + 1) % vis.len().max(1)) {
                        self.editor.set_profile(next);
                    }
                }
                Effect::SetBrightness(b) => self.set_brightness(b),
                Effect::ScreenOff => {
                    self.screen_off = true;
                    self.broadcast(DeviceCommand::SetBrightness(0));
                }
                Effect::Tick | Effect::Reset => {
                    if let Some(Some(key)) = self.editor.profiles.get_mut(profile).and_then(|p| p.key_mut(page, k)) {
                        match (&effect, key.action.as_str()) {
                            (Effect::Reset, _) => key.reset_runtime(),
                            (_, actions::COUNTER) => key.count += 1,
                            _ => key.timer_toggle(now),
                        }
                    }
                }
                Effect::NextPage => self.editor.step_tab(1),
                Effect::PrevPage => self.editor.step_tab(-1),
                Effect::GotoPage(n) => self.editor.goto_tab(n),
                Effect::OpenFolder(id) => self.editor.open_folder(id),
                Effect::Back => self.editor.back(),
                Effect::Profile(name) => {
                    match self
                        .editor
                        .profiles
                        .iter()
                        .position(|p| p.grid == self.editor.grid && p.name.trim().eq_ignore_ascii_case(&name))
                    {
                        Some(i) => {
                            self.auto_base = None;
                            self.editor.set_profile(i);
                        }
                        None => toast(ctx, ToastKind::Error, tr("toast.profile_missing"), name),
                    }
                }
                Effect::Brightness(d) => {
                    let b = (self.settings.brightness as i16 + d as i16).clamp(0, 100) as u8;
                    self.set_brightness(b);
                }
                Effect::Toggle => {
                    if let Some(Some(key)) = self
                        .editor
                        .profiles
                        .get_mut(profile)
                        .and_then(|p| p.key_mut(page, k))
                    {
                        key.state = !key.state;
                    }
                }
                Effect::Os(tasks) => self.executor.run(tasks),
            }
        }
    }

    fn set_brightness(&mut self, b: u8) {
        self.settings.brightness = b;
        self.brightness = b as f32;
        if !self.screen_off {
            self.broadcast(DeviceCommand::SetBrightness(b));
        }
    }

    fn wake_screen(&mut self) {
        self.screen_off = false;
        self.broadcast(DeviceCommand::SetBrightness(self.settings.brightness));
    }

    fn screensaver(&mut self, ctx: &egui::Context) {
        let mins = self.settings.screensaver_minutes;
        if mins == 0 || !self.devices.iter().any(Slot::connected) {
            if self.screen_off {
                self.wake_screen();
            }
            return;
        }
        let limit = Duration::from_secs(mins as u64 * 60);
        let idle = self.last_activity.elapsed();
        if !self.screen_off && idle >= limit {
            self.screen_off = true;
            self.broadcast(DeviceCommand::SetBrightness(0));
        } else if !self.screen_off {
            ctx.request_repaint_after(limit - idle);
        }
    }

    /// Follow the focused application (only profiles that list it; otherwise go back).
    fn auto_switch(&mut self, ctx: &egui::Context) {
        for app in self.focus.try_iter().collect::<Vec<_>>() {
            if !self.settings.auto_switch || app == self.own_exe {
                continue;
            }
            let grid = self.editor.grid.clone();
            let matched = self
                .editor
                .profiles
                .iter()
                .position(|p| p.grid == grid && p.apps.iter().any(|a| a.trim().eq_ignore_ascii_case(&app)));
            match matched {
                Some(i) if i != self.editor.profile => {
                    if self.auto_base.is_none() {
                        self.auto_base = Some(self.editor.current().id.clone());
                    }
                    self.editor.set_profile(i);
                    toast(
                        ctx,
                        ToastKind::Info,
                        tr("toast.profile_auto"),
                        self.editor.current().name.clone(),
                    );
                }
                Some(_) => {}
                None => {
                    if let Some(base) = self.auto_base.take()
                        && let Some(i) = self.editor.profile_by_id(&base)
                    {
                        self.editor.set_profile(i);
                    }
                }
            }
        }
    }

    fn handle_tray(&mut self, ctx: &egui::Context) {
        let events = self.tray.as_ref().map(Tray::poll).unwrap_or_default();
        for e in events {
            match e {
                TrayEvent::Show => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayEvent::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        if ctx.input(|i| i.viewport().close_requested())
            && !self.quitting
            && self.settings.close_to_tray
            && self.tray.is_some()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }

    fn handle_files(&mut self, ctx: &egui::Context) {
        for (target, path) in self.editor.files.poll() {
            match target {
                FileTarget::ImportProfile => {
                    match std::fs::read_to_string(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|s| store::parse(&s))
                    {
                        Ok(mut p) => {
                            p.id = crate::profile::new_id();
                            if p.name.trim().is_empty() {
                                p.name = path
                                    .file_stem()
                                    .map(|s| s.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                            }
                            p.fit(self.editor.key_count());
                            toast(
                                ctx,
                                ToastKind::Success,
                                tr("toast.imported"),
                                p.name.clone(),
                            );
                            self.editor.profiles.push(p);
                            self.editor.set_profile(self.editor.profiles.len() - 1);
                        }
                        Err(e) => toast(ctx, ToastKind::Error, tr("toast.import_failed"), e),
                    }
                }
                FileTarget::ElgatoArchive => match crate::import::unpack(&path) {
                    Ok(dir) => self.import_ui.offer(crate::import::scan(&dir)),
                    Err(e) => toast(ctx, ToastKind::Error, tr("toast.import_failed"), e),
                },
                FileTarget::ExportProfile(i) => {
                    let Some(p) = self.editor.profiles.get(i) else {
                        continue;
                    };
                    match store::write_atomic(&path, store::to_toml(p).as_bytes()) {
                        Ok(()) => toast(
                            ctx,
                            ToastKind::Success,
                            tr("toast.exported"),
                            path.display().to_string(),
                        ),
                        Err(e) => toast(
                            ctx,
                            ToastKind::Error,
                            tr("toast.export_failed"),
                            e.to_string(),
                        ),
                    }
                }
                FileTarget::KeyParam {
                    profile,
                    page,
                    key,
                    step,
                } => {
                    let file = path.to_string_lossy().into_owned();
                    let Some(pi) = self.editor.profile_by_id(&profile) else {
                        continue;
                    };
                    let Some(page) = self.editor.profiles[pi].page_index(page) else {
                        continue;
                    };
                    let Some(Some(k)) = self.editor.profiles[pi].key_mut(page, key) else {
                        continue;
                    };
                    match step.and_then(|s| k.steps.get_mut(s)) {
                        Some(s) => s.param = file,
                        None if step.is_none() => {
                            if k.action == actions::OPEN_APP
                                && let Some(png) = platform::cache_exe_icon(&file)
                            {
                                k.image = png;
                            }
                            k.param = file;
                        }
                        None => {}
                    }
                }
            }
        }
    }

    /// Persist profiles (when changed) and settings; cheap when nothing changed.
    fn save(&mut self, force: bool) {
        if !force && self.last_save.elapsed() < Duration::from_millis(800) {
            return;
        }
        self.last_save = Instant::now();
        self.autosave.save(&self.editor.profiles);
        self.settings.last_profile = self.editor.current().id.clone();
        if self.settings != self.saved_settings {
            if self.settings.autostart != self.saved_settings.autostart
                && let Err(e) = platform::set_autostart(self.settings.autostart)
            {
                log::error!("autostart: {e}");
                self.settings.autostart = self.saved_settings.autostart;
            }
            self.settings.save();
            self.saved_settings = self.settings.clone();
        }
    }

    fn undo(&mut self, redo: bool) {
        let r = if redo { self.history.redo() } else { self.history.undo() };
        if let Some((profiles, profile, page)) = r {
            self.editor.profiles = profiles;
            self.editor.set_profile(profile);
            self.editor.set_page(page);
        }
    }

    /// Keyboard control of the deck view (only while no text field has focus).
    fn keyboard(&mut self, ctx: &egui::Context, layout: KeyLayout) {
        if self.palette.open || ctx.memory(|m| m.focused().is_some()) || components::hotkey_field::recording(ctx) {
            return;
        }
        let (cmd, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
        let pressed = |k: egui::Key| ctx.input(|i| i.key_pressed(k));
        if cmd && pressed(egui::Key::Z) {
            self.undo(shift);
        }
        if cmd && pressed(egui::Key::Y) {
            self.undo(true);
        }
        // Ctrl+1…9: page tabs.
        const NUMS: [egui::Key; 9] = [
            egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4, egui::Key::Num5,
            egui::Key::Num6, egui::Key::Num7, egui::Key::Num8, egui::Key::Num9,
        ];
        if cmd && let Some(n) = NUMS.iter().position(|k| pressed(*k)) {
            self.editor.goto_tab(n);
        }
        let ed = &mut self.editor;
        let n = layout.key_count();
        let cols = layout.cols as usize;
        let mv = |d: isize| -> Option<usize> {
            let cur = ed.selected.map_or(-1, |s| s as isize);
            if cur < 0 {
                return Some(0);
            }
            let next = cur + d;
            (0..n as isize).contains(&next).then_some(next as usize)
        };
        let mut target = None;
        if !cmd {
            if pressed(egui::Key::ArrowRight) {
                target = mv(1);
            } else if pressed(egui::Key::ArrowLeft) {
                target = mv(-1);
            } else if pressed(egui::Key::ArrowDown) {
                target = mv(cols as isize);
            } else if pressed(egui::Key::ArrowUp) {
                target = mv(-(cols as isize));
            }
        }
        if let Some(t) = target {
            ed.selected = Some(t);
        }
        if pressed(egui::Key::Escape) {
            ed.selected = None;
        }
        if pressed(egui::Key::PageDown) {
            ed.step_tab(1);
        }
        if pressed(egui::Key::PageUp) {
            ed.step_tab(-1);
        }
        if pressed(egui::Key::Backspace) && ed.in_folder() {
            ed.back();
        }
        if let Some(k) = ed.selected {
            if pressed(egui::Key::Enter) {
                match ed.key(k).and_then(crate::profile::KeyConfig::folder_id) {
                    Some(id) => ed.open_folder(id),
                    None => ed.run_request = Some(k),
                }
            }
            if pressed(egui::Key::Delete) {
                ed.set_key(k, None);
            }
            if cmd && pressed(egui::Key::D) {
                ed.duplicate_key(k);
            }
            // Ctrl+C/X/V arrive as clipboard events, not key presses.
            let events = ctx.input(|i| i.events.clone());
            for e in events {
                match e {
                    egui::Event::Copy => ed.clipboard = ed.key(k).cloned(),
                    egui::Event::Cut => {
                        ed.clipboard = ed.key(k).cloned();
                        ed.set_key(k, None);
                    }
                    egui::Event::Paste(_) if ed.clipboard.is_some() => {
                        let c = ed.clipboard.clone();
                        ed.set_key(k, c);
                    }
                    _ => {}
                }
            }
        }
        if !cmd && ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(t) if t == "?"))) {
            self.shortcuts_open = true;
        }
    }

    fn commands(&self) -> Vec<CommandItem> {
        vec![
            CommandItem {
                id: "settings",
                label: tr("cmd.settings").into(),
                icon: icons::SETTINGS,
                shortcut: Some("Ctrl+,"),
            },
            CommandItem {
                id: "theme",
                label: tr("cmd.toggle_theme").into(),
                icon: icons::PALETTE,
                shortcut: None,
            },
            CommandItem {
                id: "language",
                label: tr("cmd.language").into(),
                icon: icons::LANGUAGES,
                shortcut: None,
            },
            CommandItem {
                id: "import",
                label: tr("profile.import").into(),
                icon: icons::FILE_INPUT,
                shortcut: None,
            },
            CommandItem {
                id: "export",
                label: tr("profile.export").into(),
                icon: icons::FILE_OUTPUT,
                shortcut: None,
            },
            CommandItem { id: "undo", label: tr("cmd.undo").into(), icon: icons::ARROW_LEFT, shortcut: Some("Ctrl+Z") },
            CommandItem { id: "redo", label: tr("cmd.redo").into(), icon: icons::ARROW_RIGHT, shortcut: Some("Ctrl+Y") },
            CommandItem { id: "new_profile", label: tr("profile.new").into(), icon: icons::PLUS, shortcut: None },
            CommandItem { id: "edit_profile", label: tr("profile.edit").into(), icon: icons::PENCIL, shortcut: None },
            CommandItem { id: "add_page", label: tr("page.add").into(), icon: icons::LAYERS, shortcut: None },
            CommandItem { id: "dup_key", label: tr("key.duplicate").into(), icon: icons::COPY_PLUS, shortcut: Some("Ctrl+D") },
            CommandItem { id: "dup_page", label: tr("page.duplicate").into(), icon: icons::COPY_PLUS, shortcut: None },
            CommandItem { id: "dup_profile", label: tr("profile.duplicate").into(), icon: icons::COPY_PLUS, shortcut: None },
            CommandItem { id: "screen_off", label: tr("action.screen_off").into(), icon: icons::MONITOR_OFF, shortcut: None },
            CommandItem { id: "next_page", label: tr("action.next_page").into(), icon: icons::CHEVRON_RIGHT, shortcut: Some("Bild ↓") },
            CommandItem { id: "prev_page", label: tr("action.prev_page").into(), icon: icons::CHEVRON_LEFT, shortcut: Some("Bild ↑") },
            CommandItem { id: "elgato", label: tr("import.title").into(), icon: icons::DOWNLOAD, shortcut: None },
            CommandItem { id: "elgato_file", label: tr("import.file").into(), icon: icons::FILE_INPUT, shortcut: None },
            CommandItem { id: "shortcuts", label: tr("cmd.shortcuts").into(), icon: icons::KEYBOARD, shortcut: Some("?") },
            CommandItem {
                id: "gallery",
                label: tr("cmd.toggle_gallery").into(),
                icon: icons::LAYOUT_GRID,
                shortcut: Some("F12"),
            },
            CommandItem {
                id: "test_pattern",
                label: tr("cmd.test_pattern").into(),
                icon: icons::SPARKLES,
                shortcut: None,
            },
            CommandItem {
                id: "reset",
                label: tr("cmd.reset_device").into(),
                icon: icons::REFRESH_CW,
                shortcut: None,
            },
        ]
        .into_iter()
        .filter(|c| DEV_TOOLS || c.id != "gallery")
        .collect()
    }

    fn run_command(&mut self, ctx: &egui::Context, id: &str) {
        match id {
            "settings" => self.settings_open = true,
            "theme" => theme::toggle(ctx),
            "gallery" => self.show_gallery = DEV_TOOLS && !self.show_gallery,
            "language" => {
                self.settings.language = if i18n::lang() == Lang::En {
                    LangPref::De
                } else {
                    LangPref::En
                };
                apply_language(self.settings.language);
            }
            "import" => deck::import_profile(ctx, &self.editor),
            "export" => deck::export_profile(ctx, &self.editor),
            "reset" => self.devices[self.active].handle.send(DeviceCommand::Reset),
            "undo" => self.undo(false),
            "redo" => self.undo(true),
            "new_profile" => {
                let n = self.editor.key_count();
                let name = format!("{} {}", tr("profile.default"), self.editor.profiles.len() + 1);
                self.editor.profiles.push(crate::profile::Profile::new(name, n));
                self.editor.set_profile(self.editor.profiles.len() - 1);
            }
            "edit_profile" => {
                self.editor.rename_buf = self.editor.current().name.clone();
                self.editor.apps_buf = self.editor.current().apps.join(", ");
                self.editor.rename_open = true;
            }
            "add_page" => {
                let n = self.editor.key_count();
                let p = self.editor.current_mut().add_page(n);
                self.editor.set_page(p);
            }
            "dup_key" => {
                if let Some(k) = self.editor.selected {
                    self.editor.duplicate_key(k);
                }
            }
            "dup_page" => self.editor.duplicate_page(),
            "dup_profile" => self.editor.duplicate_profile(),
            "screen_off" => {
                self.screen_off = true;
                self.broadcast(DeviceCommand::SetBrightness(0));
            }
            "next_page" => self.editor.step_tab(1),
            "prev_page" => self.editor.step_tab(-1),
            "elgato" => self.import_ui.offer_installed(),
            "elgato_file" => self.editor.files.open(
                ctx,
                FileTarget::ElgatoArchive,
                Some((tr("import.file_filter"), &["streamDeckProfile", "streamDeckProfilesBackup"])),
            ),
            "shortcuts" => self.shortcuts_open = true,
            "test_pattern" => {
                let slot = &self.devices[self.active];
                if let DeviceStatus::Connected(info) = &slot.status {
                    let n = info.layout.key_count();
                    for k in 0..n {
                        let c = theme::shimmer(k as f32 / n as f32);
                        slot.handle.send(DeviceCommand::SetKeyImage {
                            key: k as u8,
                            image: KeyImage::solid(info.layout.key_size, [c.r(), c.g(), c.b()]),
                        });
                    }
                    // Show the real keys again on the next change.
                    self.editor.resync();
                }
            }
            _ => {}
        }
    }
}

/// Overview of the keyboard shortcuts (`?`).
fn shortcuts_dialog(ctx: &egui::Context, open: &mut bool) {
    const ROWS: &[(&str, &str)] = &[
        ("Ctrl+K", "cmd.palette"),
        ("Ctrl+Z / Ctrl+Y", "cmd.undo_redo"),
        ("← → ↑ ↓", "shortcut.select"),
        ("Enter", "shortcut.run"),
        ("Entf / Delete", "key.clear"),
        ("Ctrl+C / X / V", "shortcut.clipboard"),
        ("Ctrl+D", "key.duplicate"),
        ("Ctrl+1 … 9", "shortcut.goto_page"),
        ("Bild ↑ / Bild ↓", "shortcut.pages"),
        ("Backspace", "folder.back"),
        ("Esc", "shortcut.deselect"),
        ("Ctrl+,", "cmd.settings"),
        ("F12", "cmd.toggle_gallery"),
    ];
    components::Dialog::new("shortcuts", tr("cmd.shortcuts")).width(440.0).show(ctx, open, |ui, _| {
        egui::Grid::new("shortcut-grid").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
            for (keys, label) in ROWS.iter().filter(|r| DEV_TOOLS || r.1 != "cmd.toggle_gallery") {
                ui.add(components::Badge::new(keys).variant(components::BadgeVariant::Outline));
                ui.label(tr(label));
                ui.end_row();
            }
        });
    });
}

fn apply_language(pref: LangPref) {
    i18n::set_lang(match pref {
        LangPref::System => Lang::from_system(),
        LangPref::En => Lang::En,
        LangPref::De => Lang::De,
    });
}

/// Returns whether the applied theme is dark.
fn apply_theme(ctx: &egui::Context, pref: ThemePref) -> bool {
    let dark = match pref {
        ThemePref::System => ctx.system_theme().is_none_or(|t| t == egui::Theme::Dark),
        ThemePref::Dark => true,
        ThemePref::Light => false,
    };
    theme::apply(ctx, if dark { Theme::DARK } else { Theme::LIGHT });
    dark
}

impl eframe::App for BismuthApp {
    /// Runs before every frame and also while the window is hidden in the tray,
    /// so the deck keeps working without a visible window.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_device_events(ctx);
        self.check_holds(ctx);
        for e in self.executor.errors() {
            toast(ctx, ToastKind::Error, tr("toast.action_failed"), e.0);
        }
        self.auto_switch(ctx);
        self.handle_tray(ctx);
        self.handle_files(ctx);
        if let Some(k) = self.editor.run_request.take() {
            self.press(ctx, k);
        }
        self.editor.live = self.live.get();
        self.plugins.watch(self.editor.plugin_specs());
        self.screensaver(ctx);
        self.editor.adopt_new();
        // Toolbar device list: connected decks, in slot order.
        let connected: Vec<usize> = (0..self.devices.len()).filter(|&i| self.devices[i].connected()).collect();
        if let Some(pick) = self.editor.device_pick.take()
            && let Some(&i) = connected.get(pick)
        {
            self.activate(i);
        }
        self.editor.devices = connected
            .iter()
            .map(|&i| match &self.devices[i].status {
                DeviceStatus::Connected(info) if connected.len() > 1 => format!("{} · {}", info.model_name, info.serial),
                DeviceStatus::Connected(info) => info.model_name.to_string(),
                _ => String::new(),
            })
            .collect();
        self.editor.device = connected.iter().position(|&i| i == self.active).unwrap_or(0);
        for i in 0..self.devices.len() {
            let DeviceStatus::Connected(info) = &self.devices[i].status else { continue };
            let layout = info.layout;
            self.with_slot(i, |app| {
                app.editor.deck_anim.enabled = app.settings.deck_animations;
                let slot = &app.devices[i];
                app.editor.sync_device(ctx, &slot.handle, layout, &slot.pressed);
            });
        }
        self.save(false);
        ctx.request_repaint_after(Duration::from_secs(1));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // A hotkey field that is recording owns the keyboard (flag from the last frame).
        let recording = components::hotkey_field::recording(&ctx);
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("hotkey-recording"), false));
        if DEV_TOOLS && !recording && ctx.input(|i| i.key_pressed(egui::Key::F12)) {
            self.show_gallery = !self.show_gallery;
        }
        if !recording && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
            self.palette.toggle();
        }
        if !recording && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)) {
            self.settings_open = true;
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
        if bar.open_settings {
            self.settings_open = true;
        }

        let layout = self.layout();
        let mut open_palette = false;
        if self.show_gallery {
            egui::CentralPanel::no_frame()
                .frame(egui::Frame::new().fill(t.bg))
                .show(ui, |ui| {
                    open_palette = gallery::gallery(ui, &mut self.gallery);
                });
        } else {
            let line = egui::Stroke::new(1.0, t.border);
            // One hairline per panel, on its inner edge only (no boxes, no doubled corners).
            // Right panel: the action list, or the key editor while an assigned key is selected.
            let editing = self.editor.selected.and_then(|i| self.editor.key(i)).is_some();
            let wide = theme::anim(&ctx, egui::Id::unique("side-editing"), editing);
            let side = egui::Panel::right("action-sidebar")
                .exact_size(300.0 + 60.0 * wide)
                .frame(egui::Frame::new().fill(t.card))
                .show(ui, |ui| {
                    // Cross-fade when switching between list and editor.
                    let k = theme::transition(&ctx, egui::Id::unique("side-swap"), editing, 0.0, 0.15);
                    ui.multiply_opacity(0.4 + 0.6 * k);
                    if editing {
                        // Fixed width: content never widens the panel (that would push it
                        // off the window); it wraps or clips instead.
                        let w = ui.available_width();
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .max_width(w)
                            .show(ui, |ui| {
                                ui.set_max_width(w);
                                inspector::inspector(ui, &mut self.editor);
                            });
                    } else {
                        sidebar::sidebar(ui, &mut self.editor);
                    }
                })
                .response
                .rect;
            ui.painter().vline(side.left(), side.y_range(), line);
            let before = self.editor.profile;
            egui::CentralPanel::no_frame()
                .frame(egui::Frame::new().fill(t.bg))
                .show(ui, |ui| {
                    deck::deck(
                        ui,
                        &mut self.editor,
                        &self.devices[self.active].status,
                        layout,
                        &self.devices[self.active].pressed,
                    );
                });
            if self.editor.profile != before {
                // A manual choice ends the automatic switch.
                self.auto_base = None;
            }
            deck::drag_ghost(&ctx, &mut self.editor, layout);
            if egui::DragAndDrop::has_any_payload(&ctx) {
                // Whatever is under the pointer, a drag shows the closed hand.
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            self.keyboard(&ctx, layout);
        }
        if open_palette {
            self.palette.toggle();
        }

        let before = (self.settings.theme, self.settings.language);
        if let Some(name) = settings::settings_dialog(&ctx, &mut self.settings_open, &mut self.settings) {
            match crate::profile::backup::restore(&name) {
                Ok(profiles) => {
                    self.editor.profiles = profiles;
                    let layout = self.layout();
                    self.editor.fit(layout);
                    let first = self.editor.visible().first().copied().unwrap_or(0);
                    self.editor.set_profile(first);
                    self.editor.resync();
                    toast(&ctx, ToastKind::Success, tr("toast.restored"), name);
                }
                Err(e) => toast(&ctx, ToastKind::Error, tr("toast.restore_failed"), e),
            }
        }
        if self.settings.brightness as f32 != self.brightness {
            self.set_brightness(self.settings.brightness);
        }
        if before.0 != self.settings.theme {
            self.applied_dark = apply_theme(&ctx, self.settings.theme);
        }
        if before.1 != self.settings.language {
            apply_language(self.settings.language);
        }

        if std::mem::take(&mut self.editor.elgato_request) {
            self.import_ui.offer_installed();
        }
        self.import_ui.show(&ctx, &mut self.editor, layout);
        shortcuts_dialog(&ctx, &mut self.shortcuts_open);

        let items = self.commands();
        if let Some(id) = self.palette.show(&ctx, &items) {
            self.run_command(&ctx, id);
        }
        // The title bar / palette toggle the theme directly: remember it as a choice.
        let dark = theme::current(&ctx).is_dark();
        if dark != self.applied_dark {
            self.applied_dark = dark;
            self.settings.theme = if dark {
                ThemePref::Dark
            } else {
                ThemePref::Light
            };
        }
        self.history.track(&self.editor.profiles, self.editor.profile, self.editor.page);
        components::toast::show(&ctx);
        titlebar::resize_handles(&ctx);
    }

    fn on_exit(&mut self) {
        self.save(true);
    }
}

/// Layout used while no device is connected (the first known model).
fn default_layout() -> KeyLayout {
    dev::known_models()
        .first()
        .map(|m| m.layout())
        .unwrap_or(KeyLayout {
            rows: 3,
            cols: 5,
            key_size: 72,
        })
}
