//! Files on disk: `<config>/profiles/<id>.toml`, `<config>/settings.toml`, `<config>/icons/`.
//! Writes are atomic (temp file + rename).

use super::Profile;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// `%APPDATA%\Bismuth` on Windows, `$XDG_CONFIG_HOME/bismuth` (or `~/.config/bismuth`) elsewhere.
/// `BISMUTH_CONFIG_DIR` overrides it (tests, portable installs).
pub fn config_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("BISMUTH_CONFIG_DIR") {
        return PathBuf::from(d);
    }
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    base.unwrap_or_else(|| PathBuf::from("."))
        .join(if cfg!(windows) { "Bismuth" } else { "bismuth" })
}

pub fn profiles_dir() -> PathBuf {
    config_dir().join("profiles")
}

pub fn icons_dir() -> PathBuf {
    config_dir().join("icons")
}

pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}

/// Parse a profile file (also used for import).
pub fn parse(text: &str) -> Result<Profile, String> {
    toml::from_str::<Profile>(text).map_err(|e| e.message().to_owned())
}

pub fn to_toml(p: &Profile) -> String {
    toml::to_string_pretty(p).unwrap_or_default()
}

/// Load every profile, sorted by name. Broken files are skipped (and logged).
pub fn load_all() -> Vec<Profile> {
    load_from(&profiles_dir())
}

/// All profiles stored as `.toml` in `dir`.
pub fn load_from(dir: &Path) -> Vec<Profile> {
    let mut out = Vec::new();
    let Ok(dir) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in dir.flatten() {
        let path = e.path();
        if path.extension().is_none_or(|x| x != "toml") {
            continue;
        }
        match std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|s| parse(&s))
        {
            Ok(mut p) => {
                // The file name is the id.
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    p.id = stem.to_owned();
                }
                out.push(p);
            }
            Err(e) => log::warn!("skipping {}: {e}", path.display()),
        }
    }
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// Writes profiles whose TOML changed since the last call; removes files of deleted
/// profiles (kept as `.toml.bak`).
#[derive(Default)]
pub struct Autosave {
    written: HashMap<String, String>,
}

impl Autosave {
    /// Remember what is on disk right after loading, so nothing is rewritten needlessly.
    pub fn new(loaded: &[Profile]) -> Self {
        Self {
            written: loaded.iter().map(|p| (p.id.clone(), to_toml(p))).collect(),
        }
    }

    pub fn save(&mut self, profiles: &[Profile]) {
        let dir = profiles_dir();
        for p in profiles {
            let text = to_toml(p);
            if self.written.get(&p.id) != Some(&text) {
                match write_atomic(&dir.join(format!("{}.toml", p.id)), text.as_bytes()) {
                    Ok(()) => {
                        self.written.insert(p.id.clone(), text);
                    }
                    Err(e) => log::error!("saving profile {}: {e}", p.name),
                }
            }
        }
        let gone: Vec<String> = self
            .written
            .keys()
            .filter(|id| !profiles.iter().any(|p| &p.id == *id))
            .cloned()
            .collect();
        for id in gone {
            let f = dir.join(format!("{id}.toml"));
            if let Err(e) = std::fs::rename(&f, f.with_extension("toml.bak")) {
                log::warn!("removing {}: {e}", f.display());
            }
            self.written.remove(&id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::KeyConfig;

    #[test]
    fn autosave_writes_loads_and_removes() {
        let dir = std::env::temp_dir().join(format!("bismuth-test-{}", super::super::new_id()));
        // SAFETY: tests in this module are the only users of this variable.
        unsafe { std::env::set_var("BISMUTH_CONFIG_DIR", &dir) };
        let mut a = Profile::new("Zeta", 15);
        *a.key_mut(0, 2).unwrap() = Some(KeyConfig::for_action("media.mute"));
        let b = Profile::new("alpha", 15);
        let mut save = Autosave::default();
        save.save(&[a.clone(), b.clone()]);
        let loaded = load_all();
        assert_eq!(
            loaded.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["alpha", "Zeta"]
        );
        let mut back = loaded[1].clone();
        back.fit(15);
        assert_eq!(back, a);
        save.save(std::slice::from_ref(&b));
        assert_eq!(load_all().len(), 1);
        assert!(profiles_dir().join(format!("{}.toml.bak", a.id)).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
