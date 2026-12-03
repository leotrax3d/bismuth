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
        };
        ed.fit_count(key_count);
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

    pub fn selected_mut(&mut self) -> Option<&mut KeyConfig> {
        let (page, idx) = (self.page, self.selected?);
        self.current_mut().key_mut(page, idx)?.as_mut()
    }

    fn fit_count(&mut self, n: usize) {
        for p in &mut self.profiles {
            p.fit(n);
        }
        if self.selected.is_some_and(|s| s >= n) {
            self.selected = None;
        }
        self.page = self.page.min(self.current().pages.len() - 1);
    }

    /// Make every profile match the device layout and keep indices valid.
    pub fn fit(&mut self, layout: KeyLayout) {
        self.fit_count(layout.key_count());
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
        self.key(idx).map_or_else(KeyVisual::blank, |k| {
            let now = chrono::Utc::now().timestamp_millis();
            let v = k.runtime_value(now).or_else(|| self.live.value(&k.action));
            k.visual(v.as_deref())
        })
    }

    /// Forget what the device shows (after a (re)connect or wake-up).
    pub fn resync(&mut self) {
        self.synced.clear();
    }

    /// Push changed key images to the device. Cheap when nothing changed.
    pub fn sync_device(&mut self, ctx: &egui::Context, device: &DeviceHandle, layout: KeyLayout) {
        let n = layout.key_count();
        self.synced.resize(n, None);
        for k in 0..n {
            let v = self.visual(k);
            let h = v.hash64();
            if self.synced[k] != Some(h) {
                let image = self.images.get(ctx, &v, layout.key_size).1.clone();
                device.send(DeviceCommand::SetKeyImage {
                    key: k as u8,
                    image,
                });
                self.synced[k] = Some(h);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
