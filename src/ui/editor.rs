//! Editor state shared by the deck view, inspector and action sidebar.

use crate::actions::{self, Category, live::LiveData};
use crate::device::{DeviceCommand, DeviceHandle, KeyImage, KeyLayout};
use crate::i18n::tr;
use crate::profile::{KeyConfig, Profile};
use crate::render::{self, KeyVisual};
use crossbeam_channel::{Receiver, Sender, unbounded};
use eframe::egui::{self, TextureHandle};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// What is being dragged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DragPayload {
    Action(&'static str),
    Key(usize),
    /// A stored key from "My actions": (folder, item).
    Preset(usize, usize),
}

/// Rendered key images, shared by UI preview and device (same pixels for both).
#[derive(Default)]
pub struct KeyImages {
    map: HashMap<(u64, u32), (TextureHandle, KeyImage)>,
}

impl KeyImages {
    pub fn get(
        &mut self,
        ctx: &egui::Context,
        v: &KeyVisual,
        size: u32,
    ) -> &(TextureHandle, KeyImage) {
        if self.map.len() > 512 {
            self.map.clear();
        }
        self.map.entry((v.hash64(), size)).or_insert_with(|| {
            let img = render::render_key(v, size);
            let color = egui::ColorImage::from_rgb([size as usize, size as usize], img.as_raw());
            let tex = ctx.load_texture(
                format!("key-{:x}", v.hash64()),
                color,
                egui::TextureOptions::LINEAR,
            );
            (tex, KeyImage::new(img))
        })
    }
}

/// Pixel size for showing a key `points` wide on screen: sharp at any display
/// scale, rounded so small layout changes reuse the cached image.
pub fn screen_px(ctx: &egui::Context, points: f32) -> u32 {
    let px = (points * ctx.pixels_per_point()).ceil() as u32;
    px.div_ceil(16) * 16
}

/// Where a picked file goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileTarget {
    ImportProfile,
    /// `.streamDeckProfile` / `.streamDeckProfilesBackup` from the Elgato app.
    ElgatoArchive,
    ExportProfile(usize),
    /// Parameter of a key (profile, page id, key index) or of one of its steps.
    KeyParam {
        profile: String,
        page: u32,
        key: usize,
        step: Option<usize>,
    },
}

/// Native file dialogs run on their own thread so the UI never blocks.
pub struct FileDialogs {
    tx: Sender<(FileTarget, PathBuf)>,
    rx: Receiver<(FileTarget, PathBuf)>,
}

impl Default for FileDialogs {
    fn default() -> Self {
        let (tx, rx) = unbounded();
        Self { tx, rx }
    }
}

impl FileDialogs {
    pub fn open(
        &self,
        ctx: &egui::Context,
        target: FileTarget,
        filter: Option<(&'static str, &'static [&'static str])>,
    ) {
        self.spawn(ctx, target, filter, None);
    }

    pub fn save(&self, ctx: &egui::Context, target: FileTarget, name: String) {
        self.spawn(
            ctx,
            target,
            Some((tr("file.profile"), &["toml"])),
            Some(name),
        );
    }

    fn spawn(
        &self,
        ctx: &egui::Context,
        target: FileTarget,
        filter: Option<(&'static str, &'static [&'static str])>,
        save_as: Option<String>,
    ) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let mut d = rfd::FileDialog::new();
            if let Some((name, ext)) = filter {
                d = d.add_filter(name, ext);
            }
            let picked = match save_as {
                Some(name) => d.set_file_name(name).save_file(),
                None => d.pick_file(),
            };
            if let Some(p) = picked {
                let _ = tx.send((target, p));
                ctx.request_repaint();
            }
        });
    }

    pub fn poll(&self) -> Vec<(FileTarget, PathBuf)> {
        self.rx.try_iter().collect()
    }
}

pub struct Editor {
    pub profiles: Vec<Profile>,
    pub profile: usize,
    pub page: usize,
    pub selected: Option<usize>,
    pub clipboard: Option<KeyConfig>,
    pub search: String,
    pub collapsed: HashSet<Category>,
    pub images: KeyImages,
    pub rename_open: bool,
    pub rename_buf: String,
    pub apps_buf: String,
    pub live: LiveData,
    pub files: FileDialogs,
    /// Key "pressed" from the UI (context menu → run), handled by the app like a device press.
    pub run_request: Option<usize>,
    /// "Import from Elgato" was chosen in a menu (handled by the app).
    pub elgato_request: bool,
    /// Pages to return to from folders.
    stack: Vec<usize>,
    /// Image hash currently on each device key.
    synced: Vec<Option<u64>>,
    pub deck_anim: super::deck_anim::DeckAnim,
    /// "My actions" folders in the sidebar.
    pub library: crate::profile::library::Library,
    /// Folder being renamed in the sidebar, with its edit buffer.
    pub lib_rename: Option<(usize, String)>,
    /// Folders collapsed in the sidebar.
    pub lib_collapsed: std::collections::HashSet<usize>,
    /// Grid of the device being edited; only profiles for it are shown.
    pub grid: String,
    /// Connected decks (labels) and which one is edited; filled by the app each frame.
    pub devices: Vec<String>,
    pub device: usize,
    /// A different deck was picked in the toolbar.
    pub device_pick: Option<usize>,
}

/// What one device shows: its profile, page and folder path, plus device-side state.
/// The editor works on one view at a time; the others wait in their device slot.
#[derive(Default)]
pub struct View {
    profile: usize,
    page: usize,
    stack: Vec<usize>,
    grid: String,
    synced: Vec<Option<u64>>,
    deck_anim: super::deck_anim::DeckAnim,
}

impl Editor {
    pub fn new(profiles: Vec<Profile>, key_count: usize) -> Self {
        let profiles = if profiles.is_empty() {
            vec![Profile::new(tr("profile.default"), key_count)]
        } else {
            profiles
        };
        let mut ed = Self {
            profiles,
            profile: 0,
            page: 0,
            selected: None,
            clipboard: None,
            search: String::new(),
            collapsed: HashSet::new(),
            images: KeyImages::default(),
            rename_open: false,
            rename_buf: String::new(),
            apps_buf: String::new(),
            live: LiveData::default(),
            files: FileDialogs::default(),
            run_request: None,
            elgato_request: false,
            stack: Vec::new(),
            synced: Vec::new(),
            deck_anim: Default::default(),
            library: Default::default(),
            lib_rename: None,
            lib_collapsed: Default::default(),
            grid: String::new(),
            devices: Vec::new(),
            device: 0,
            device_pick: None,
        };
        // Only unbound profiles take the start size; bound ones keep their own grid.
        for p in ed.profiles.iter_mut().filter(|p| p.grid.is_empty()) {
            p.fit(key_count);
        }
        ed
    }

    pub fn current(&self) -> &Profile {
        &self.profiles[self.profile]
    }

    pub fn current_mut(&mut self) -> &mut Profile {
        &mut self.profiles[self.profile]
    }

    pub fn key(&self, idx: usize) -> Option<&KeyConfig> {
        self.current().key(self.page, idx)
    }

    pub fn key_count(&self) -> usize {
        self.current().pages.first().map_or(0, |p| p.keys.len())
    }

    /// Assign a key. Folder keys get their own folder page; replacing a folder key removes it.
    pub fn set_key(&mut self, idx: usize, cfg: Option<KeyConfig>) {
        let page = self.page;
        let old_folder = self.key(idx).and_then(KeyConfig::folder_id);
        let mut cfg = cfg;
        if let Some(c) = cfg.as_mut()
            && c.action == actions::FOLDER
            && (c.folder_id().is_none() || c.folder_id() != old_folder)
        {
            let n = self.key_count();
            let name = if c.title.trim().is_empty() {
                tr("action.folder").to_owned()
            } else {
                c.title.trim().to_owned()
            };
            c.param = self.current_mut().add_folder(n, &name).to_string();
        }
        let new_folder = cfg.as_ref().and_then(KeyConfig::folder_id);
        let page_id = self.current().pages[page].id;
        if let Some(slot) = self.current_mut().key_mut(page, idx) {
            *slot = cfg;
        }
        if let Some(id) = old_folder.filter(|id| Some(*id) != new_folder)
            && let Some(i) = self.current().page_index(id)
        {
            self.current_mut().remove_page(i);
            // Indices may have shifted: find our page again.
            self.page = self.current().page_index(page_id).unwrap_or(0);
            self.stack.clear();
        }
    }

    /// Copy a key into the next free slot of the page (not folders). Returns the slot.
    pub fn duplicate_key(&mut self, idx: usize) -> Option<usize> {
        let k = self.key(idx).filter(|k| k.folder_id().is_none())?.fresh_copy();
        let n = self.key_count();
        let free = (idx + 1..n).chain(0..idx).find(|&i| self.key(i).is_none())?;
        self.set_key(free, Some(k));
        self.selected = Some(free);
        Some(free)
    }

    pub fn duplicate_page(&mut self) {
        let i = self.page;
        if self.in_folder() {
            return;
        }
        self.page = self.current_mut().duplicate_page(i);
        self.selected = None;
    }

    pub fn duplicate_profile(&mut self) {
        let mut p = self.current().clone();
        p.id = crate::profile::new_id();
        p.name = format!("{} {}", p.name, tr("profile.copy_suffix"));
        p.apps.clear();
        self.profiles.push(p);
        self.set_profile(self.profiles.len() - 1);
    }

    pub fn selected_key_clone(&self) -> Option<KeyConfig> {
        self.selected.and_then(|i| self.key(i)).cloned()
    }

    pub fn selected_mut(&mut self) -> Option<&mut KeyConfig> {
        let (page, idx) = (self.page, self.selected?);
        self.current_mut().key_mut(page, idx)?.as_mut()
    }

    /// Show the profiles for `layout`'s grid. Profiles of other grids keep their keys;
    /// unbound ones are adopted; a grid without profiles gets a default one.
    pub fn fit(&mut self, layout: KeyLayout) {
        let grid = layout.grid();
        let n = layout.key_count();
        for p in &mut self.profiles {
            if p.grid.is_empty() {
                p.grid = grid.clone();
            }
            if p.grid == grid {
                p.fit(n);
            }
        }
        if !self.profiles.iter().any(|p| p.grid == grid) {
            let mut p = Profile::new(tr("profile.default"), n);
            p.grid = grid.clone();
            self.profiles.push(p);
        }
        self.grid = grid;
        if self.current().grid != self.grid {
            let first = self.visible()[0];
            self.set_profile(first);
        }
        if self.selected.is_some_and(|s| s >= n) {
            self.selected = None;
        }
        self.page = self.page.min(self.current().pages.len() - 1);
    }

    /// Indices of the profiles for the current grid.
    pub fn visible(&self) -> Vec<usize> {
        (0..self.profiles.len()).filter(|&i| self.profiles[i].grid == self.grid).collect()
    }

    /// Bind new (imported, created) profiles to the current grid.
    pub fn adopt_new(&mut self) {
        let n = self.key_count_for_grid();
        for p in &mut self.profiles {
            if p.grid.is_empty() && !self.grid.is_empty() {
                p.grid = self.grid.clone();
                p.fit(n);
            }
        }
    }

    fn key_count_for_grid(&self) -> usize {
        self.grid
            .split_once('x')
            .and_then(|(r, c)| Some(r.parse::<usize>().ok()? * c.parse::<usize>().ok()?))
            .unwrap_or_else(|| self.key_count())
    }

    /// Exchange the editor's view with `v` (switch which device is being handled).
    pub fn swap_view(&mut self, v: &mut View) {
        std::mem::swap(&mut self.profile, &mut v.profile);
        std::mem::swap(&mut self.page, &mut v.page);
        std::mem::swap(&mut self.stack, &mut v.stack);
        std::mem::swap(&mut self.grid, &mut v.grid);
        std::mem::swap(&mut self.synced, &mut v.synced);
        std::mem::swap(&mut self.deck_anim, &mut v.deck_anim);
        self.profile = self.profile.min(self.profiles.len() - 1);
        self.page = self.page.min(self.current().pages.len() - 1);
    }

    pub fn set_page(&mut self, page: usize) {
        self.page = page.min(self.current().pages.len() - 1);
        if !self.current().pages[self.page].folder {
            self.stack.clear();
        }
    }

    /// The `n`-th normal page (tabs), wrapping.
    pub fn goto_tab(&mut self, n: usize) {
        let tabs = self.current().tab_pages();
        if let Some(&p) = tabs.get(n) {
            self.set_page(p);
            self.selected = None;
        }
    }

    /// Move `d` tabs from the current (or the folder's parent) page.
    pub fn step_tab(&mut self, d: isize) {
        let tabs = self.current().tab_pages();
        let base = self.stack.first().copied().unwrap_or(self.page);
        let cur = tabs.iter().position(|&p| p == base).unwrap_or(0) as isize;
        let n = tabs.len() as isize;
        self.goto_tab(((cur + d) % n + n) as usize % n.max(1) as usize);
    }

    pub fn open_folder(&mut self, id: u32) {
        if let Some(i) = self.current().page_index(id) {
            self.stack.push(self.page);
            self.page = i;
            self.selected = None;
        }
    }

    pub fn back(&mut self) {
        let to = self
            .stack
            .pop()
            .or_else(|| self.current().tab_pages().first().copied())
            .unwrap_or(0);
        self.page = to.min(self.current().pages.len() - 1);
        self.selected = None;
    }

    pub fn in_folder(&self) -> bool {
        self.current()
            .pages
            .get(self.page)
            .is_some_and(|p| p.folder)
    }

    pub fn set_profile(&mut self, i: usize) {
        self.profile = i.min(self.profiles.len() - 1);
        self.page = self.current().tab_pages().first().copied().unwrap_or(0);
        self.selected = None;
        self.stack.clear();
    }

    pub fn profile_by_id(&self, id: &str) -> Option<usize> {
        self.profiles.iter().position(|p| p.id == id)
    }

    pub fn visual(&self, idx: usize) -> KeyVisual {
        if let Some((owner, tile, span)) = self.chart_owner(idx) {
            let k = self.key(owner).expect("chart owner exists");
            // Charts show only the curve and the key's own title, no numbers.
            let mut v = k.visual(None);
            v.icon.clear();
            v.image.clear();
            v.chart = self.live.series(&k.action).unwrap_or_default();
            if v.chart.is_empty() {
                v.chart.push(0);
            }
            v.tile = tile;
            v.span = span;
            if tile > 0 {
                v.title.clear();
            }
            return v;
        }
        self.key(idx).map_or_else(KeyVisual::blank, |k| {
            let now = chrono::Utc::now().timestamp_millis();
            let reply = (k.action == "plugin.run").then(|| actions::plugins::reply(&k.param)).flatten();
            let value = if k.action.starts_with("audio.app_") {
                Some(self.live.app_level(&k.param))
            } else if let Some(r) = &reply {
                r.title.clone()
            } else {
                k.runtime_value(now).or_else(|| self.live.value(&k.action))
            };
            let mut v = k.visual(value.as_deref());
            self.reflect_state(k, &mut v);
            if let Some(icon) = reply.and_then(|r| r.icon)
                && let Some((_, glyph)) = crate::theme::icons::all_named().iter().find(|(n, _)| *n == icon)
                && k.image.is_empty()
            {
                v.icon = (*glyph).to_owned();
            }
            v
        })
    }

    /// Show the real system state on mute / mic / camera keys that use their default icon.
    fn reflect_state(&self, k: &KeyConfig, v: &mut KeyVisual) {
        use crate::theme::icons;
        let audio = self.live.audio.as_ref();
        let (state, on_icon, off_icon) = match k.action.as_str() {
            "media.mute" => (audio.map(|a| a.muted), icons::VOLUME_X, icons::VOLUME_2),
            "media.mic_mute" => (audio.and_then(|a| a.mic_muted), icons::MIC_OFF, icons::MIC),
            "audio.app_mute" => (audio.and_then(|a| a.app(&k.param)).map(|a| a.muted), icons::VOLUME_X, icons::VOLUME_2),
            "live.camera" => (self.live.camera.map(|c| !c), icons::VIDEO_OFF, icons::VIDEO),
            _ => return,
        };
        let default = actions::find(&k.action).map(|d| d.icon).unwrap_or_default();
        if let Some(on) = state
            && (k.icon.is_empty() || k.icon == default)
            && k.image.is_empty()
        {
            v.icon = if on { on_icon } else { off_icon }.to_owned();
        }
    }

    /// Parameters of the plugin keys on the current page (polled in the background).
    pub fn plugin_specs(&self) -> Vec<String> {
        (0..self.key_count())
            .filter_map(|i| self.key(i))
            .filter(|k| k.action == "plugin.run")
            .map(|k| k.param.trim().to_owned())
            .collect()
    }

    /// Columns of the current grid.
    pub fn cols(&self) -> usize {
        self.grid
            .split_once('x')
            .and_then(|(_, c)| c.parse().ok())
            .unwrap_or(5)
    }

    /// The chart key drawn on key `idx`: (owner key, part, width in keys).
    /// A chart extends to the right within its row and covers what lies there.
    pub fn chart_owner(&self, idx: usize) -> Option<(usize, u8, u8)> {
        let cols = self.cols().max(1);
        let col = idx % cols;
        for d in 0..=col {
            let owner = idx - d;
            let Some(k) = self.key(owner) else { continue };
            if k.chart && actions::live::has_chart(&k.action) {
                let span = (k.span.max(1) as usize).min(cols - col + d);
                return (d < span).then_some((owner, d as u8, span as u8));
            }
        }
        None
    }

    /// Forget what the device shows (after a (re)connect or wake-up).
    pub fn resync(&mut self) {
        self.synced.clear();
    }

    /// Push changed key images to the device. Cheap when nothing changed.
    /// Animations (see `deck_anim`) add frames on top of the key images.
    pub fn sync_device(&mut self, ctx: &egui::Context, device: &DeviceHandle, layout: KeyLayout, pressed: &[bool]) {
        use super::deck_anim::{FRAME, Frame, frame_hash};
        let n = layout.key_count();
        self.synced.resize(n, None);
        // Pages of one profile slide (direction by page order); folders and profiles wave.
        let folders: Vec<bool> = self.current().pages.iter().map(|p| p.folder).collect();
        let is_folder = |p: usize| folders.get(p).copied().unwrap_or(false);
        let slide = |old: (usize, usize), new: (usize, usize)| {
            (old.0 == new.0 && !is_folder(old.1) && !is_folder(new.1)).then_some(if new.1 > old.1 { 1 } else { -1 })
        };
        let view = (self.profile, self.page);
        self.deck_anim.view(view, slide);
        // Pass 1: what every key shows (with its press animation).
        let mut visuals = Vec::with_capacity(n);
        let mut contents = Vec::with_capacity(n);
        let mut running = false;
        for k in 0..n {
            let down = pressed.get(k).copied().unwrap_or(false);
            let action = self.key(k).map(|c| c.action.clone()).unwrap_or_default();
            self.deck_anim.press(k, down, &action);
            let mut v = self.visual(k);
            if let Some((angle, scale, dy)) = self.deck_anim.icon_fx(k) {
                (v.icon_angle, v.icon_scale, v.icon_dy) = (angle, scale, dy);
                running = true;
            }
            contents.push(Some(self.images.get(ctx, &v, layout.key_size).1.clone()));
            visuals.push(v);
        }
        // Pass 2: send what changed.
        for k in 0..n {
            if let Some(frame) = self.deck_anim.slide_frame(layout, k, &contents) {
                running = true;
                if let Some(image) = frame {
                    device.send(DeviceCommand::SetKeyImage { key: k as u8, image });
                }
                self.synced[k] = None; // resend the real image when the slide ends
                continue;
            }
            let (frame, anim) = self.deck_anim.frame(layout, k, pressed.get(k).copied().unwrap_or(false));
            running |= anim;
            if frame == Frame::Hold {
                continue;
            }
            let content_hash = visuals[k].hash64();
            let h = frame_hash(content_hash, frame);
            if self.synced[k] != Some(h)
                && let Some(content) = &contents[k]
            {
                let image = self.deck_anim.image(frame, content, content_hash);
                device.send(DeviceCommand::SetKeyImage { key: k as u8, image });
                self.synced[k] = Some(h);
            }
        }
        self.deck_anim.slide_sent();
        self.deck_anim.contents = contents;
        if running {
            ctx.request_repaint_after(FRAME);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grids_keep_their_profiles() {
        let mk2 = KeyLayout { rows: 3, cols: 5, key_size: 72 };
        let xl = KeyLayout { rows: 4, cols: 8, key_size: 96 };
        let mut ed = Editor::new(Vec::new(), 15);
        ed.fit(xl);
        assert_eq!(ed.key_count(), 32);
        ed.set_key(31, Some(KeyConfig::for_action("media.mute")));
        let xl_profile = ed.profile;
        ed.fit(mk2);
        assert_eq!(ed.key_count(), 15, "MK.2 gets its own profile");
        assert_ne!(ed.profile, xl_profile);
        assert!(ed.profiles[xl_profile].key(0, 31).is_some(), "XL keys untouched");
        assert_eq!(ed.visible().len(), 1);
    }

    #[test]
    fn duplicate_page_copies_folders() {
        let mut ed = Editor::new(Vec::new(), 15);
        ed.set_key(4, Some(KeyConfig::for_action(actions::FOLDER)));
        ed.set_key(5, Some(KeyConfig::for_action("media.mute")));
        assert_eq!(ed.duplicate_key(5), Some(6));
        assert_eq!(ed.duplicate_key(4), None, "folders are not duplicated");
        ed.duplicate_page();
        assert_eq!(ed.page, 1);
        let a = ed.current().pages[0].keys[4].as_ref().unwrap().folder_id();
        let b = ed.key(4).unwrap().folder_id();
        assert_ne!(a, b, "copy got its own folder");
        assert!(ed.current().page_index(b.unwrap()).is_some());
    }

    #[test]
    fn folders_open_close_and_clean_up() {
        let mut ed = Editor::new(Vec::new(), 15);
        ed.set_key(4, Some(KeyConfig::for_action(actions::FOLDER)));
        let id = ed.key(4).unwrap().folder_id().unwrap();
        assert_eq!(ed.current().pages.len(), 2);
        ed.open_folder(id);
        assert!(ed.in_folder());
        assert_eq!(ed.key(0).unwrap().action, actions::BACK);
        ed.back();
        assert_eq!(ed.page, 0);
        ed.set_key(4, None);
        assert_eq!(
            ed.current().pages.len(),
            1,
            "folder page removed with its key"
        );
    }

    #[test]
    fn tab_navigation_skips_folders() {
        let mut ed = Editor::new(Vec::new(), 15);
        ed.set_key(0, Some(KeyConfig::for_action(actions::FOLDER)));
        let n = ed.key_count();
        ed.current_mut().add_page(n);
        ed.step_tab(1);
        assert_eq!(ed.page, 2);
        ed.step_tab(1);
        assert_eq!(ed.page, 0);
        ed.step_tab(-1);
        assert_eq!(ed.page, 2);
    }
}
