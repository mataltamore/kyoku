//! Shared application state, available to every command through `app.state::<AppState>()`.

use crate::{editor::EditorSession, library::Track, menu::MenuHandles, playlist_store::PlaylistStore, prompt::PromptSession, settings::Settings};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Component, Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64},
        Mutex, MutexGuard,
    },
};

/// Locks a mutex; a poisoned lock (a panic elsewhere) is not fatal for this app.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// A song in the queue. The player window owns the queue; this is only the mirror.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct QueueItem {
    pub path: String,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub duration: f64,
}

/// Name of the folder that holds the app's files, both the settings/playlists (in the roaming app data folder on
/// Windows) and the web view's own storage (in the local app data folder).
pub const DATA_FOLDER: &str = "Kyoku";

/// The folder name used by earlier versions. Its content is moved to `DATA_FOLDER` on the first start.
pub const OLD_DATA_FOLDER: &str = "Kyoku Config";

/// Moves `<base>/Kyoku Config` to `<base>/Kyoku` (only when the new folder does not exist yet) and returns the new path.
pub fn migrate_folder(base: &Path) -> PathBuf {
    let (old, new) = (base.join(OLD_DATA_FOLDER), base.join(DATA_FOLDER));
    if old.is_dir() && !new.exists() {
        let _ = std::fs::rename(&old, &new);
    }
    new
}

pub struct AppState {
    /// settings.json and playlists.json.
    pub data_dir: PathBuf,
    /// The web view's storage (volume, cache). Every window must use the same one.
    pub webview_dir: PathBuf,
    pub settings: Mutex<Settings>,
    pub playlists: Mutex<PlaylistStore>,
    /// Parsed tracks for the Playlists window.
    pub track_cache: Mutex<HashMap<PathBuf, Track>>,
    /// Mirror of the player window's queue (View menu label, Queue window).
    pub queue: Mutex<Vec<QueueItem>>,
    /// The selected song; drives File > Edit metadata.
    pub selected: Mutex<Option<PathBuf>>,
    /// The song the row context menu was opened for.
    pub row_menu_target: Mutex<Option<PathBuf>>,
    pub prompts: Mutex<HashMap<String, PromptSession>>,
    pub editor: Mutex<Option<EditorSession>>,
    pub menu: Mutex<Option<MenuHandles>>,
    /// True while a song plays (reported by the player window).
    pub playing: AtomicBool,
    /// Keeps the computer awake while a song plays.
    pub awake: Mutex<Option<keepawake::KeepAwake>>,
    /// A newer library scan cancels an older one.
    pub scan_id: AtomicU64,
    pub prompt_seq: AtomicU64,
    pub quitting: AtomicBool,
}

impl AppState {
    pub fn new(data_dir: PathBuf, webview_dir: PathBuf) -> Self {
        let settings = Settings::load(&data_dir.join("settings.json"));
        let playlists = PlaylistStore::new(data_dir.join("playlists.json"));
        Self {
            data_dir,
            webview_dir,
            settings: Mutex::new(settings),
            playlists: Mutex::new(playlists),
            track_cache: Mutex::default(),
            queue: Mutex::default(),
            selected: Mutex::default(),
            row_menu_target: Mutex::default(),
            prompts: Mutex::default(),
            editor: Mutex::default(),
            menu: Mutex::default(),
            playing: AtomicBool::new(false),
            awake: Mutex::default(),
            scan_id: AtomicU64::new(0),
            prompt_seq: AtomicU64::new(0),
            quitting: AtomicBool::new(false),
        }
    }

    pub fn settings_path(&self) -> PathBuf {
        self.data_dir.join("settings.json")
    }

    pub fn playlists_path(&self) -> PathBuf {
        self.data_dir.join("playlists.json")
    }

    pub fn save_settings(&self) {
        lock(&self.settings).save(&self.settings_path());
    }

    /// True only for audio files inside the source folder (any depth).
    /// Every path that comes from a window goes through this check.
    pub fn in_source(&self, path: &str) -> bool {
        let settings = lock(&self.settings);
        !settings.source_dir.is_empty()
            && crate::library::audio_mime(Path::new(path)).is_some()
            && is_inside(Path::new(&settings.source_dir), Path::new(path))
    }
}

/// True when `path` is somewhere below `dir`. Paths with `..` are refused; on Windows the comparison ignores case.
pub fn is_inside(dir: &Path, path: &Path) -> bool {
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return false;
    }
    let same = |a: Component, b: Component| {
        a == b || (cfg!(windows) && a.as_os_str().to_string_lossy().eq_ignore_ascii_case(&b.as_os_str().to_string_lossy()))
    };
    let (mut base, mut inner) = (dir.components(), path.components());
    loop {
        match (base.next(), inner.next()) {
            (None, Some(_)) => return true,
            (Some(a), Some(b)) if same(a, b) => {}
            _ => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inside_means_strictly_below_the_folder() {
        let dir = Path::new("/music");
        assert!(is_inside(dir, Path::new("/music/a.mp3")));
        assert!(is_inside(dir, Path::new("/music/x/y/a.mp3")));
        assert!(!is_inside(dir, Path::new("/music")));
        assert!(!is_inside(dir, Path::new("/music2/a.mp3")));
        assert!(!is_inside(dir, Path::new("/music/../etc/a.mp3")));
        assert!(!is_inside(dir, Path::new("/other/a.mp3")));
    }
}
