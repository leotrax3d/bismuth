//! Profiles, pages and key configurations (in memory; persistence follows in phase 3).
//! Page sizes always come from the device's `KeyLayout`.

use crate::actions;
use crate::render::KeyVisual;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyConfig {
    pub action: String,
    pub title: String,
    /// Lucide glyph; defaults to the action's icon.
    pub icon: String,
    pub background: [u8; 3],
    pub foreground: [u8; 3],
    pub param: String,
}

impl KeyConfig {
    pub fn for_action(id: &str) -> Self {
        let def = actions::find(id);
        Self {
            action: id.to_owned(),
            title: String::new(),
            icon: def.map(|d| d.icon.to_owned()).unwrap_or_default(),
            background: [24, 24, 27],
            foreground: [250, 250, 250],
            param: String::new(),
        }
    }

    pub fn visual(&self) -> KeyVisual {
        KeyVisual { background: self.background, foreground: self.foreground, icon: self.icon.clone(), title: self.title.clone() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Page {
    pub keys: Vec<Option<KeyConfig>>,
}

impl Page {
    pub fn new(key_count: usize) -> Self {
        Self { keys: vec![None; key_count] }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub pages: Vec<Page>,
}

impl Profile {
    pub fn new(name: impl Into<String>, key_count: usize) -> Self {
        Self { name: name.into(), pages: vec![Page::new(key_count)] }
    }

    /// Grow/shrink every page to `key_count` keys (e.g. after a different model connects).
    pub fn fit(&mut self, key_count: usize) {
        for p in &mut self.pages {
            p.keys.resize(key_count, None);
        }
        if self.pages.is_empty() {
            self.pages.push(Page::new(key_count));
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

    pub fn add_page(&mut self, key_count: usize) -> usize {
        self.pages.push(Page::new(key_count));
        self.pages.len() - 1
    }

    /// Remove a page; the last remaining page is never removed.
    pub fn remove_page(&mut self, page: usize) -> bool {
        if self.pages.len() > 1 && page < self.pages.len() {
            self.pages.remove(page);
            true
        } else {
            false
        }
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
}
