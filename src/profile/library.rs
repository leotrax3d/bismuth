//! "My actions": configured keys (including whole sequences) kept in folders in the
//! sidebar, ready to be dragged onto any key. Stored in `<config>/library.toml`.

use super::{KeyConfig, store};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Folder {
    pub name: String,
    pub items: Vec<KeyConfig>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub folders: Vec<Folder>,
}

fn path() -> std::path::PathBuf {
    store::config_dir().join("library.toml")
}

impl Library {
    pub fn load() -> Self {
        std::fs::read_to_string(path())
            .ok()
            .and_then(|t| toml::from_str(&t).map_err(|e| log::warn!("library.toml: {e}")).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        match toml::to_string(self) {
            Ok(text) => {
                if let Err(e) = store::write_atomic(&path(), text.as_bytes()) {
                    log::error!("saving library: {e}");
                }
            }
            Err(e) => log::error!("library: {e}"),
        }
    }

    /// Store a copy of `key` (without counters or toggle state) in folder `f`.
    pub fn add(&mut self, f: usize, key: &KeyConfig) {
        if let Some(folder) = self.folders.get_mut(f) {
            folder.items.push(key.fresh_copy());
        }
    }

    /// The label of a stored key: its title, else its action's name.
    pub fn label(k: &KeyConfig) -> String {
        if !k.title.trim().is_empty() {
            k.title.trim().to_owned()
        } else {
            crate::actions::find(&k.action).map_or_else(|| k.action.clone(), |d| d.name().to_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_keeps_sequences() {
        let mut k = KeyConfig::for_action(crate::actions::MULTI);
        k.title = "Start stream".into();
        k.steps = vec![super::super::Step { action: "sys.hotkey".into(), param: "F1".into(), delay_ms: 500 }];
        k.count = 7;
        let mut lib = Library { folders: vec![Folder { name: "Stream".into(), items: vec![] }] };
        lib.add(0, &k);
        let back: Library = toml::from_str(&toml::to_string(&lib).unwrap()).unwrap();
        assert_eq!(back, lib);
        assert_eq!(back.folders[0].items[0].count, 0);
        assert_eq!(Library::label(&back.folders[0].items[0]), "Start stream");
    }
}
