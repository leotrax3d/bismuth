//! Editor state shared by the deck view, inspector and action sidebar.

use crate::actions::Category;
use crate::device::{DeviceCommand, DeviceHandle, KeyImage, KeyLayout};
use crate::i18n::tr;
use crate::profile::{KeyConfig, Profile};
use crate::render::{self, KeyVisual};
use eframe::egui::{self, TextureHandle};
use std::collections::{HashMap, HashSet};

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
    pub fn get(&mut self, ctx: &egui::Context, v: &KeyVisual, size: u32) -> &(TextureHandle, KeyImage) {
        if self.map.len() > 512 {
            self.map.clear();
        }
        self.map.entry((v.hash64(), size)).or_insert_with(|| {
            let img = render::render_key(v, size);
            let color = egui::ColorImage::from_rgb([size as usize, size as usize], img.as_raw());
            let tex = ctx.load_texture(format!("key-{:x}", v.hash64()), color, egui::TextureOptions::LINEAR);
            (tex, KeyImage::new(img))
        })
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
    /// Image hash currently on each device key.
    synced: Vec<Option<u64>>,
}

impl Editor {
    pub fn new(key_count: usize) -> Self {
        Self {
            profiles: vec![Profile::new(tr("profile.default"), key_count)],
            profile: 0,
            page: 0,
            selected: None,
            clipboard: None,
            search: String::new(),
            collapsed: HashSet::new(),
            images: KeyImages::default(),
            rename_open: false,
            rename_buf: String::new(),
            synced: Vec::new(),
        }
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

    pub fn set_key(&mut self, idx: usize, cfg: Option<KeyConfig>) {
        let page = self.page;
        if let Some(slot) = self.current_mut().key_mut(page, idx) {
            *slot = cfg;
        }
    }

    pub fn selected_mut(&mut self) -> Option<&mut KeyConfig> {
        let (page, idx) = (self.page, self.selected?);
        self.current_mut().key_mut(page, idx)?.as_mut()
    }

    /// Make every profile match the device layout and keep indices valid.
    pub fn fit(&mut self, layout: KeyLayout) {
        let n = layout.key_count();
        for p in &mut self.profiles {
            p.fit(n);
        }
        if self.selected.is_some_and(|s| s >= n) {
            self.selected = None;
        }
        self.page = self.page.min(self.current().pages.len() - 1);
    }

    pub fn set_page(&mut self, page: usize) {
        self.page = page.min(self.current().pages.len() - 1);
    }

    pub fn set_profile(&mut self, i: usize) {
        self.profile = i.min(self.profiles.len() - 1);
        self.page = 0;
        self.selected = None;
    }

    pub fn visual(&self, idx: usize) -> KeyVisual {
        self.key(idx).map_or_else(KeyVisual::blank, KeyConfig::visual)
    }

    /// Forget what the device shows (after a (re)connect).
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
                device.send(DeviceCommand::SetKeyImage { key: k as u8, image });
                self.synced[k] = Some(h);
            }
        }
    }
}
