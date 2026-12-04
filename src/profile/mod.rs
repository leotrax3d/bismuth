//! Profiles, pages and key configurations. Stored as TOML (see [`store`]).
//! Page sizes always come from the device's `KeyLayout`.

pub mod backup;
pub mod library;
pub mod settings;
pub mod store;
pub mod templates;

use crate::actions;
use crate::render::KeyVisual;
use serde::{Deserialize, Serialize};

/// One step of a multi action, or one side of a toggle.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    pub action: String,
    pub param: String,
    /// Wait before this step (multi actions only).
    pub delay_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyConfig {
    pub action: String,
    pub title: String,
    /// Lucide glyph; defaults to the action's icon.
    pub icon: String,
    /// PNG shown instead of the glyph (e.g. extracted from an .exe).
    pub image: String,
    /// The picture is full-key artwork (imported from Elgato) rather than an icon.
    pub image_fill: bool,
    pub background: [u8; 3],
    pub foreground: [u8; 3],
    pub param: String,
    /// Sub-actions of a multi action (in order) or a toggle (on, off).
    pub steps: Vec<Step>,
    /// Toggle: look while switched on.
    pub alt_icon: String,
    pub alt_title: String,
    /// Toggle: current state.
    pub state: bool,
    /// Runs when the key is held (long press) instead of the normal action.
    pub hold: Option<Step>,
    /// Live keys: draw the history as a chart instead of only the value.
    pub chart: bool,
    /// Chart width in keys (extends to the right); 0 or 1 = this key only.
    pub span: u8,
    /// Counter value.
    pub count: i64,
    /// Stopwatch / countdown: milliseconds counted while stopped.
    pub timer_ms: u64,
    /// Stopwatch / countdown: running since (unix ms).
    pub timer_since: Option<i64>,
}

impl Default for KeyConfig {
    fn default() -> Self {
        Self {
            action: String::new(),
            title: String::new(),
            icon: String::new(),
            image: String::new(),
            image_fill: false,
            background: [24, 24, 27],
            foreground: [250, 250, 250],
            param: String::new(),
            steps: Vec::new(),
            alt_icon: String::new(),
            alt_title: String::new(),
            state: false,
            hold: None,
            chart: false,
            span: 1,
            count: 0,
            timer_ms: 0,
            timer_since: None,
        }
    }
}

impl KeyConfig {
    pub fn for_action(id: &str) -> Self {
        let def = actions::find(id);
        let mut k = Self {
            action: id.to_owned(),
            icon: def.map(|d| d.icon.to_owned()).unwrap_or_default(),
            ..Default::default()
        };
        if id == actions::TOGGLE {
            k.steps = vec![Step::default(), Step::default()];
            k.alt_icon = k.icon.clone();
        }
        k
    }

    /// Elapsed timer milliseconds at `now` (unix ms).
    pub fn timer_elapsed(&self, now: i64) -> u64 {
        self.timer_ms + self.timer_since.map_or(0, |t| (now - t).max(0) as u64)
    }

    /// Start or stop the timer.
    pub fn timer_toggle(&mut self, now: i64) {
        match self.timer_since.take() {
            Some(t) => self.timer_ms += (now - t).max(0) as u64,
            None => self.timer_since = Some(now),
        }
    }

    /// Clears runtime values (counter, timer, toggle state).
    pub fn reset_runtime(&mut self) {
        self.count = 0;
        self.timer_ms = 0;
        self.timer_since = None;
    }

    /// Text of counters and timers at `now` (unix ms); `None` for other actions.
    pub fn runtime_value(&self, now: i64) -> Option<String> {
        let clock = |secs: u64| {
            if secs >= 3600 {
                format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
            } else {
                format!("{}:{:02}", secs / 60, secs % 60)
            }
        };
        match self.action.as_str() {
            actions::COUNTER => Some(self.count.to_string()),
            actions::STOPWATCH => Some(clock(self.timer_elapsed(now) / 1000)),
            actions::COUNTDOWN => {
                let total = actions::parse_duration(&self.param).unwrap_or(300) * 1000;
                Some(clock(total.saturating_sub(self.timer_elapsed(now)).div_ceil(1000)))
            }
            _ => None,
        }
    }

    /// How the key looks right now. `live` replaces the title for live keys (clock, CPU…).
    pub fn visual(&self, live: Option<&str>) -> KeyVisual {
        let on = self.action == actions::TOGGLE && self.state;
        let (icon, title) = if on {
            (&self.alt_icon, &self.alt_title)
        } else {
            (&self.icon, &self.title)
        };
        let title = match live {
            Some(v) if title.trim().is_empty() => v.to_owned(),
            Some(v) => format!("{} {v}", title.trim()),
            None => title.clone(),
        };
        KeyVisual {
            background: self.background,
            foreground: self.foreground,
            icon: if self.image.is_empty() {
                icon.clone()
            } else {
                String::new()
            },
            image: self.image.clone(),
            fill: self.image_fill && !self.image.is_empty(),
            title,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    pub id: u32,
    pub name: String,
    /// Folder pages are opened by a folder key and hidden from the page tabs.
    pub folder: bool,
    #[serde(with = "slots")]
    pub keys: Vec<Option<KeyConfig>>,
}

impl Page {
    pub fn new(id: u32, key_count: usize) -> Self {
        Self {
            id,
            keys: vec![None; key_count],
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// Stable id, also the file name.
    pub id: String,
    pub name: String,
    /// Executable names (e.g. `obs64.exe`) that activate this profile automatically.
    pub apps: Vec<String>,
    /// Key grid this profile is made for (`rows x cols`, e.g. `3x5`); empty = not yet bound.
    pub grid: String,
    pub pages: Vec<Page>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            id: new_id(),
            name: String::new(),
            apps: Vec::new(),
            grid: String::new(),
            pages: Vec::new(),
        }
    }
}

/// A short random-ish id (time + counter), good enough for file names.
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        "{:x}{:04x}",
        t as u64,
        N.fetch_add(1, Ordering::Relaxed) & 0xffff
    )
}

impl Profile {
    pub fn new(name: impl Into<String>, key_count: usize) -> Self {
        Self {
            name: name.into(),
            pages: vec![Page::new(1, key_count)],
            ..Default::default()
        }
    }

    /// Grow/shrink every page to `key_count` keys (e.g. after a different model connects).
    pub fn fit(&mut self, key_count: usize) {
        if self.pages.is_empty() {
            self.pages.push(Page::new(1, key_count));
        }
        if !self.pages.iter().any(|p| !p.folder) {
            self.pages[0].folder = false;
        }
        for p in &mut self.pages {
            p.keys.resize(key_count, None);
        }
        // Repair duplicate/zero ids (hand-edited files).
        let mut seen = std::collections::HashSet::new();
        let mut next = self.pages.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        for p in &mut self.pages {
            if p.id == 0 || !seen.insert(p.id) {
                p.id = next;
                seen.insert(next);
                next += 1;
            }
        }
    }

    pub fn key(&self, page: usize, key: usize) -> Option<&KeyConfig> {
        self.pages.get(page)?.keys.get(key)?.as_ref()
    }

    pub fn key_mut(&mut self, page: usize, key: usize) -> Option<&mut Option<KeyConfig>> {
        self.pages.get_mut(page)?.keys.get_mut(key)
    }

    /// Swap two keys on one page (drag & drop between keys).
    pub fn swap(&mut self, page: usize, a: usize, b: usize) {
        if let Some(p) = self.pages.get_mut(page)
            && a < p.keys.len()
            && b < p.keys.len()
        {
            p.keys.swap(a, b);
        }
    }

    fn next_page_id(&self) -> u32 {
        self.pages.iter().map(|p| p.id).max().unwrap_or(0) + 1
    }

    pub fn add_page(&mut self, key_count: usize) -> usize {
        let id = self.next_page_id();
        self.pages.push(Page::new(id, key_count));
        self.pages.len() - 1
    }

    /// Copy a page (folders inside it are copied too). Returns the new page's index.
    pub fn duplicate_page(&mut self, i: usize) -> usize {
        let mut page = self.pages[i].clone();
        page.id = self.next_page_id();
        self.pages.push(page.clone());
        let new = self.pages.len() - 1;
        for (k, slot) in page.keys.iter().enumerate() {
            if let Some(fid) = slot.as_ref().and_then(KeyConfig::folder_id)
                && let Some(fi) = self.page_index(fid)
            {
                let copy = self.duplicate_page(fi);
                let id = self.pages[copy].id;
                if let Some(Some(key)) = self.pages[new].keys.get_mut(k) {
                    key.param = id.to_string();
                }
            }
        }
        // Keep a copied tab next to its original.
        if !self.pages[new].folder {
            let p = self.pages.remove(new);
            let at = (i + 1).min(self.pages.len());
            self.pages.insert(at, p);
            return at;
        }
        new
    }

    /// Create a folder page; its first key is a "back" key. Returns the page id.
    pub fn add_folder(&mut self, key_count: usize, name: &str) -> u32 {
        let id = self.next_page_id();
        let mut p = Page::new(id, key_count);
        p.folder = true;
        p.name = name.to_owned();
        if let Some(k) = p.keys.first_mut() {
            *k = Some(KeyConfig::for_action(actions::BACK));
        }
        self.pages.push(p);
        id
    }

    pub fn page_index(&self, id: u32) -> Option<usize> {
        self.pages.iter().position(|p| p.id == id)
    }

    /// Indices of normal (non-folder) pages, in order.
    pub fn tab_pages(&self) -> Vec<usize> {
        (0..self.pages.len())
            .filter(|&i| !self.pages[i].folder)
            .collect()
    }

    /// Remove a page; the last remaining normal page is never removed.
    /// Folder pages opened from the removed page are removed too.
    pub fn remove_page(&mut self, page: usize) -> bool {
        let Some(p) = self.pages.get(page) else {
            return false;
        };
        if !p.folder && self.tab_pages().len() <= 1 {
            return false;
        }
        let folders: Vec<u32> = p
            .keys
            .iter()
            .flatten()
            .filter_map(KeyConfig::folder_id)
            .collect();
        self.pages.remove(page);
        for id in folders {
            if let Some(i) = self.page_index(id) {
                self.remove_page(i);
            }
        }
        true
    }
}

impl KeyConfig {
    /// Page id a folder key opens.
    /// A copy without counters, timers or toggle state.
    pub fn fresh_copy(&self) -> Self {
        let mut k = self.clone();
        k.reset_runtime();
        k.state = false;
        k
    }

    pub fn folder_id(&self) -> Option<u32> {
        (self.action == actions::FOLDER)
            .then(|| self.param.trim().parse().ok())
            .flatten()
    }
}

/// TOML has no null, so a page stores only its assigned keys, each with its index.
mod slots {
    use super::KeyConfig;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    struct Slot {
        index: usize,
        #[serde(flatten)]
        key: KeyConfig,
    }

    pub fn serialize<S: Serializer>(keys: &[Option<KeyConfig>], s: S) -> Result<S::Ok, S::Error> {
        let v: Vec<Slot> = keys
            .iter()
            .enumerate()
            .filter_map(|(index, k)| {
                Some(Slot {
                    index,
                    key: k.clone()?,
                })
            })
            .collect();
        v.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Vec<Option<KeyConfig>>, D::Error> {
        let v = Vec::<Slot>::deserialize(d)?;
        let len = v.iter().map(|s| s.index + 1).max().unwrap_or(0).min(4096);
        let mut keys = vec![None; len];
        for s in v {
            if s.index < len {
                keys[s.index] = Some(s.key);
            }
        }
        Ok(keys)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_follows_layout() {
        let mut p = Profile::new("A", 15);
        p.add_page(15);
        p.fit(32);
        assert!(p.pages.iter().all(|pg| pg.keys.len() == 32));
        p.fit(6);
        assert!(p.pages.iter().all(|pg| pg.keys.len() == 6));
    }

    #[test]
    fn swap_and_pages() {
        let mut p = Profile::new("A", 15);
        *p.key_mut(0, 0).unwrap() = Some(KeyConfig::for_action("media.play_pause"));
        p.swap(0, 0, 14);
        assert!(p.key(0, 0).is_none());
        assert_eq!(p.key(0, 14).unwrap().action, "media.play_pause");
        p.swap(0, 0, 99); // out of range: no-op
        assert!(!p.remove_page(0));
        let i = p.add_page(15);
        assert!(p.remove_page(i));
    }

    #[test]
    fn default_icon_from_action() {
        let k = KeyConfig::for_action("sys.open_url");
        assert_eq!(k.icon, crate::theme::icons::GLOBE);
    }

    #[test]
    fn folders_are_removed_with_their_page() {
        let mut p = Profile::new("A", 15);
        let second = p.add_page(15);
        let fid = p.add_folder(15, "F");
        let mut k = KeyConfig::for_action(actions::FOLDER);
        k.param = fid.to_string();
        *p.key_mut(second, 3).unwrap() = Some(k);
        assert_eq!(p.tab_pages(), vec![0, 1]);
        assert_eq!(
            p.key(p.page_index(fid).unwrap(), 0).unwrap().action,
            actions::BACK
        );
        assert!(p.remove_page(second));
        assert_eq!(p.pages.len(), 1);
    }

    #[test]
    fn toml_roundtrip_keeps_sparse_keys() {
        let mut p = Profile::new("Stream", 15);
        let mut k = KeyConfig::for_action(actions::MULTI);
        k.steps = vec![Step {
            action: "sys.hotkey".into(),
            param: "Ctrl+C".into(),
            delay_ms: 0,
        }];
        *p.key_mut(0, 7).unwrap() = Some(k);
        p.apps = vec!["obs64.exe".into()];
        let s = toml::to_string(&p).unwrap();
        let mut back: Profile = toml::from_str(&s).unwrap();
        back.fit(15);
        assert_eq!(back, p);
    }

    #[test]
    fn toggle_visual_uses_state() {
        let mut k = KeyConfig::for_action(actions::TOGGLE);
        k.title = "Off".into();
        k.alt_title = "On".into();
        assert_eq!(k.visual(None).title, "Off");
        k.state = true;
        assert_eq!(k.visual(None).title, "On");
        assert_eq!(
            KeyConfig::for_action("live.clock")
                .visual(Some("12:00"))
                .title,
            "12:00"
        );
    }
}
