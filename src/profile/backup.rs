//! Automatic daily backups of all profiles and the settings.
//!
//! `<config>/backups/<YYYY-MM-DD>/` holds a copy of every profile file and
//! `settings.toml`. The newest [`KEEP`] backups are kept.

use super::{Profile, store};
use std::path::{Path, PathBuf};

pub const KEEP: usize = 14;

pub fn dir() -> PathBuf {
    store::config_dir().join("backups")
}

/// A backup folder: its name (date, or date and time) and how many profiles it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    pub name: String,
    pub profiles: usize,
}

fn copy_into(target: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(target)?;
    for e in std::fs::read_dir(store::profiles_dir())?.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "toml") {
            std::fs::copy(&p, target.join(e.file_name()))?;
        }
    }
    let settings = store::config_dir().join("settings.toml");
    if settings.exists() {
        std::fs::copy(settings, target.join("settings.toml"))?;
    }
    Ok(())
}

/// Make today's backup unless it exists; drop the oldest beyond [`KEEP`].
pub fn daily() {
    daily_in(&dir(), &chrono::Local::now().format("%Y-%m-%d").to_string());
}

fn daily_in(root: &Path, today: &str) {
    let target = root.join(today);
    if target.exists() || !store::profiles_dir().exists() {
        return;
    }
    if let Err(e) = copy_into(&target) {
        log::warn!("backup {}: {e}", target.display());
        return;
    }
    prune(root);
}

fn prune(root: &Path) {
    let mut names: Vec<String> = list_in(root).into_iter().map(|b| b.name).collect();
    if names.len() > KEEP {
        for n in names.split_off(KEEP) {
            let _ = std::fs::remove_dir_all(root.join(n));
        }
    }
}

/// Backups, newest first.
pub fn list() -> Vec<Backup> {
    list_in(&dir())
}

fn list_in(root: &Path) -> Vec<Backup> {
    let mut out: Vec<Backup> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| Backup {
            name: e.file_name().to_string_lossy().into_owned(),
            profiles: std::fs::read_dir(e.path())
                .into_iter()
                .flatten()
                .flatten()
                .filter(|f| f.path().extension().is_some_and(|x| x == "toml") && f.file_name() != "settings.toml")
                .count(),
        })
        .collect();
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}

/// The profiles of backup `name`. The current state is saved as a backup first,
/// so a restore can itself be undone.
pub fn restore(name: &str) -> Result<Vec<Profile>, String> {
    let src = dir().join(name);
    let profiles = store::load_from(&src);
    if profiles.is_empty() {
        return Err(format!("{name}: no profiles"));
    }
    let now = chrono::Local::now().format("%Y-%m-%d %H-%M-%S").to_string();
    copy_into(&dir().join(now)).map_err(|e| e.to_string())?;
    Ok(profiles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_newest_first_and_prunes() {
        let root = std::env::temp_dir().join(format!("bismuth-backup-{}", super::super::new_id()));
        for d in 1..=(KEEP + 3) {
            let p = root.join(format!("2026-01-{d:02}"));
            std::fs::create_dir_all(&p).unwrap();
            std::fs::write(p.join("a.toml"), "").unwrap();
            std::fs::write(p.join("settings.toml"), "").unwrap();
        }
        prune(&root);
        let l = list_in(&root);
        assert_eq!(l.len(), KEEP);
        assert_eq!(l[0].name, format!("2026-01-{:02}", KEEP + 3));
        assert_eq!(l[0].profiles, 1);
        let _ = std::fs::remove_dir_all(root);
    }
}
