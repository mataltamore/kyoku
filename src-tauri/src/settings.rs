//! settings.json: the music folder, background mode, theme, color mode (dark, light or system) and the metadata editing switch. Editable by hand while the app is off.

use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

/// Accent colors for Preferences > Theme, in menu order (add a color here to add a theme).
pub const THEMES: [(&str, &str); 6] = [
    ("green", "#4cd98a"),
    ("blue", "#3fb0ff"),
    ("purple", "#8b9cff"),
    ("red", "#ff6b6b"),
    ("yellow", "#f2cc4b"),
    ("orange", "#ff9f45"),
];

/// Preferences > Mode: the choices, in menu order (name in settings.json, menu text).
pub const MODES: [(&str, &str); 3] = [("dark", "Dark"), ("light", "Light"), ("system", "System default")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
    /// Follows the Windows setting (and changes with it while the app runs).
    System,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Dark => "dark",
            Mode::Light => "light",
            Mode::System => "system",
        }
    }
}

/// View > Show library as: what the main window shows (name in settings.json, menu text). The first one is the default.
pub const LIBRARY_VIEWS: [(&str, &str); 3] = [("songs", "Songs"), ("albums", "Albums"), ("playlists", "Playlists")];

/// The columns of the song list that can be collapsed (header buttons), in column order. The title always stays.
pub const COLUMNS: [&str; 6] = ["artist", "album", "genre", "track", "duration", "year"];

/// The names of `COLUMNS` that are in `names`, in column order, each once.
pub fn known_columns(names: &[String]) -> Vec<String> {
    COLUMNS.iter().filter(|c| names.iter().any(|n| n == *c)).map(|c| (*c).to_string()).collect()
}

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
    /// Preferences > Mode: "dark" (default), "light" or "system". Empty only in a file from an older version.
    #[serde(default)]
    pub mode: String,
    /// The old on/off switch (`nightMode`). Only read, to carry the choice over; never written back.
    #[serde(default, skip_serializing)]
    night_mode: Option<bool>,
    /// View > Show library as: "songs" (the list, default), "albums" or "playlists" (covers to open).
    pub library_view: String,
    /// Columns of the song list collapsed with the button in their header (names of `COLUMNS`).
    pub collapsed_columns: Vec<String>,
    /// Columns of the song list switched off in View > Show columns (names of `COLUMNS`): not shown at all.
    pub hidden_columns: Vec<String>,
    /// Preferences > Enable metadata editing: shows the Edit metadata entries (menu and right click). Off by default.
    pub metadata_editing: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { source_dir: String::new(), close_to_tray: false, theme: DEFAULT_THEME.into(), mode: Mode::Dark.name().into(), night_mode: None, library_view: LIBRARY_VIEWS[0].0.into(), collapsed_columns: Vec::new(), hidden_columns: Vec::new(), metadata_editing: false }
    }
}

impl Settings {
    /// Reads the file. A missing or unreadable file gives the defaults (and is rewritten with them).
    pub fn load(path: &Path) -> Self {
        let parsed: Option<Self> = fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok());
        let parsed = parsed.map(|mut s| {
            s.mode = s.mode().name().into(); // fills in the mode of an older file, or of an unknown name
            s.night_mode = None;
            s
        });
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

    /// The color mode. Dark when nothing valid is chosen, unless an older file switched night mode off.
    pub fn mode(&self) -> Mode {
        match self.mode.as_str() {
            "dark" => Mode::Dark,
            "light" => Mode::Light,
            "system" => Mode::System,
            _ if self.night_mode == Some(false) => Mode::Light,
            _ => Mode::Dark,
        }
    }

    /// The collapsed columns: only known names, each once, in column order (a hand edited file may hold anything).
    pub fn collapsed_columns(&self) -> Vec<String> {
        known_columns(&self.collapsed_columns)
    }

    /// The columns switched off in the View menu, cleaned the same way.
    pub fn hidden_columns(&self) -> Vec<String> {
        known_columns(&self.hidden_columns)
    }

    /// The library view, or "songs" when settings.json names an unknown one.
    pub fn library_view(&self) -> &'static str {
        LIBRARY_VIEWS.iter().find(|(name, _)| *name == self.library_view).map_or(LIBRARY_VIEWS[0].0, |v| v.0)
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
    fn dark_mode_is_the_default_and_the_old_night_mode_key_is_carried_over() {
        assert_eq!(Settings::default().mode(), Mode::Dark);
        let none: Settings = serde_json::from_str(r#"{ "theme": "blue" }"#).unwrap();
        assert_eq!(none.mode(), Mode::Dark);
        let night: Settings = serde_json::from_str(r#"{ "nightMode": true }"#).unwrap();
        assert_eq!(night.mode(), Mode::Dark);
        let day: Settings = serde_json::from_str(r#"{ "nightMode": false }"#).unwrap();
        assert_eq!(day.mode(), Mode::Light);
        let light: Settings = serde_json::from_str(r#"{ "mode": "light", "nightMode": true }"#).unwrap();
        assert_eq!(light.mode(), Mode::Light);
        let system: Settings = serde_json::from_str(r#"{ "mode": "system" }"#).unwrap();
        assert_eq!(system.mode(), Mode::System);
        let unknown: Settings = serde_json::from_str(r#"{ "mode": "purple" }"#).unwrap();
        assert_eq!(unknown.mode(), Mode::Dark);
    }

    #[test]
    fn collapsed_columns_keep_only_known_names_in_column_order() {
        assert!(Settings::default().collapsed_columns().is_empty());
        let s: Settings = serde_json::from_str(r#"{ "collapsedColumns": ["year", "bogus", "title", "genre", "year"] }"#).unwrap();
        assert_eq!(s.collapsed_columns(), vec!["genre", "year"]); // the title can not be collapsed
    }

    #[test]
    fn hidden_columns_keep_only_known_names_in_column_order() {
        assert!(Settings::default().hidden_columns().is_empty());
        let s: Settings = serde_json::from_str(r#"{ "hiddenColumns": ["year", "title", "album", "nope"] }"#).unwrap();
        assert_eq!(s.hidden_columns(), vec!["album", "year"]);
    }

    #[test]
    fn songs_is_the_default_library_view_and_unknown_names_fall_back_to_it() {
        assert_eq!(Settings::default().library_view(), "songs");
        let old: Settings = serde_json::from_str(r#"{ "theme": "blue" }"#).unwrap();
        assert_eq!(old.library_view(), "songs");
        let albums: Settings = serde_json::from_str(r#"{ "libraryView": "albums" }"#).unwrap();
        assert_eq!(albums.library_view(), "albums");
        let unknown: Settings = serde_json::from_str(r#"{ "libraryView": "grid" }"#).unwrap();
        assert_eq!(unknown.library_view(), "songs");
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
