//! settings.json: the music folder, background mode and theme. Editable by hand while the app is off.

use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

/// Accent colors for View > Choose a theme (add a color here to add a theme).
pub const THEMES: [(&str, &str); 6] = [
    ("blue", "#3fb0ff"), // default
    ("purple", "#8b9cff"),
    ("red", "#ff6b6b"),
    ("yellow", "#f2cc4b"),
    ("orange", "#ff9f45"),
    ("green", "#4cd98a"),
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// The music folder (File > Change source).
    pub source_dir: String,
    /// Background mode: closing the window hides it to the tray.
    pub close_to_tray: bool,
    /// One of the names in `THEMES`.
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self { source_dir: String::new(), close_to_tray: false, theme: THEMES[0].0.into() }
    }
}

impl Settings {
    /// Reads the file. A missing or unreadable file gives the defaults (and is rewritten with them).
    pub fn load(path: &Path) -> Self {
        let parsed = fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok());
        parsed.unwrap_or_else(|| {
            let defaults = Self::default();
            defaults.save(path);
            defaults
        })
    }

    pub fn save(&self, path: &Path) {
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, text);
        }
    }

    /// The selected theme, or the default one when settings.json names an unknown theme.
    pub fn theme_name(&self) -> &'static str {
        THEMES.iter().find(|(name, _)| *name == self.theme).unwrap_or(&THEMES[0]).0
    }

    pub fn accent(&self) -> &'static str {
        THEMES.iter().find(|(name, _)| *name == self.theme_name()).map_or(THEMES[0].1, |t| t.1)
    }
}
