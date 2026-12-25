//! settings.json: the music folder, background mode, theme, night mode and the metadata editing switch. Editable by hand while the app is off.

use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

/// Accent colors for Preferences > Choose a theme, in menu order (add a color here to add a theme).
pub const THEMES: [(&str, &str); 6] = [
    ("green", "#4cd98a"),
    ("blue", "#3fb0ff"),
    ("purple", "#8b9cff"),
    ("red", "#ff6b6b"),
    ("yellow", "#f2cc4b"),
    ("orange", "#ff9f45"),
];

/// The theme used until another one is chosen (also when settings.json names an unknown theme).
pub const DEFAULT_THEME: &str = "green";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// The music folder (File > Change source).
    pub source_dir: String,
    /// Background mode: closing the window hides it to the tray.
    pub close_to_tray: bool,
    /// One of the names in `THEMES`.
    pub theme: String,
    /// Preferences > Night mode: the dark interface (default) or, when off, the light one.
    pub night_mode: bool,
    /// File > Technical > Enable metadata editing: shows the Edit metadata entries (menu and right click). Off by default.
    pub metadata_editing: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { source_dir: String::new(), close_to_tray: false, theme: DEFAULT_THEME.into(), night_mode: true, metadata_editing: false }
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
        THEMES.iter().find(|(name, _)| *name == self.theme).map_or(DEFAULT_THEME, |t| t.0)
    }

    pub fn accent(&self) -> &'static str {
        THEMES.iter().find(|(name, _)| *name == self.theme_name()).map_or(THEMES[0].1, |t| t.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn green_is_the_default_and_unknown_themes_fall_back_to_it() {
        assert_eq!(Settings::default().theme_name(), "green");
        assert_eq!(Settings::default().accent(), "#4cd98a");
        let unknown = Settings { theme: "pink".into(), ..Settings::default() };
        assert_eq!((unknown.theme_name(), unknown.accent()), ("green", "#4cd98a"));
        let red = Settings { theme: "red".into(), ..Settings::default() };
        assert_eq!(red.accent(), "#ff6b6b");
        assert!(THEMES.iter().any(|(name, _)| *name == DEFAULT_THEME));
    }

    #[test]
    fn night_mode_is_on_by_default_and_when_the_key_is_missing() {
        assert!(Settings::default().night_mode);
        let old: Settings = serde_json::from_str(r#"{ "theme": "blue" }"#).unwrap();
        assert!(old.night_mode);
        let day: Settings = serde_json::from_str(r#"{ "nightMode": false }"#).unwrap();
        assert!(!day.night_mode);
    }

    #[test]
    fn metadata_editing_is_off_by_default_and_kept_when_the_key_is_missing() {
        assert!(!Settings::default().metadata_editing);
        let old: Settings = serde_json::from_str(r#"{ "sourceDir": "C:\\Music", "theme": "blue" }"#).unwrap();
        assert!(!old.metadata_editing);
        let on: Settings = serde_json::from_str(r#"{ "metadataEditing": true }"#).unwrap();
        assert!(on.metadata_editing);
    }
}
