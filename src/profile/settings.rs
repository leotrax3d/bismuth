//! App settings, stored in `<config>/settings.toml`.

use super::store;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePref {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LangPref {
    #[default]
    System,
    En,
    De,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemePref,
    pub language: LangPref,
    /// 0–100.
    pub brightness: u8,
    /// Turn the keys off after this many idle minutes; 0 = never.
    pub screensaver_minutes: u32,
    pub autostart: bool,
    /// The close button hides the window to the tray instead of quitting.
    pub close_to_tray: bool,
    /// Switch profiles to match the focused application.
    pub auto_switch: bool,
    /// Id of the profile shown last.
    pub last_profile: String,
    /// Animations on the device (connect sweep, page wave, press feedback).
    pub deck_animations: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemePref::System,
            language: LangPref::System,
            brightness: 70,
            screensaver_minutes: 0,
            autostart: false,
            close_to_tray: true,
            auto_switch: true,
            deck_animations: true,
            last_profile: String::new(),
        }
    }
}

/// Choices offered for the screensaver delay (minutes).
pub const SCREENSAVER_CHOICES: [u32; 6] = [0, 1, 5, 10, 30, 60];

impl Settings {
    fn path() -> std::path::PathBuf {
        store::config_dir().join("settings.toml")
    }

    pub fn load() -> Self {
        match std::fs::read_to_string(Self::path()) {
            Ok(s) => toml::from_str(&s).unwrap_or_else(|e| {
                log::warn!("settings.toml: {e}; using defaults");
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let text = toml::to_string_pretty(self).unwrap_or_default();
        if let Err(e) = store::write_atomic(&Self::path(), text.as_bytes()) {
            log::error!("saving settings: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_partial_files() {
        let s = Settings {
            theme: ThemePref::Light,
            language: LangPref::De,
            screensaver_minutes: 5,
            ..Default::default()
        };
        let back: Settings = toml::from_str(&toml::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        // Missing fields fall back to defaults.
        let partial: Settings = toml::from_str("brightness = 20").unwrap();
        assert_eq!(partial.brightness, 20);
        assert!(partial.close_to_tray);
    }
}
