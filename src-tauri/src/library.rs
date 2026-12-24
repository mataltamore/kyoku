//! The music library: scanning the source folder, the track model, and choosing the source folder.

use crate::{
    state::{lock, AppState},
    tags, windows,
};
use rayon::prelude::*;
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::atomic::Ordering,
};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::oneshot;
use walkdir::WalkDir;

/// Supported formats: extension -> mime type. Add a format here (and see `tags.rs` if its tags should be editable).
/// All of them play in the system web view (WebView2) and are read by lofty.
const AUDIO_TYPES: [(&str, &str); 8] = [
    ("opus", "audio/ogg"),
    ("mp3", "audio/mpeg"),
    ("flac", "audio/flac"),
    ("ogg", "audio/ogg"),
    ("oga", "audio/ogg"),
    ("wav", "audio/wav"),
    ("m4a", "audio/mp4"),
    ("aac", "audio/aac"),
];

/// Songs are sent to the window in batches of this size.
const BATCH: usize = 24;

pub fn audio_mime(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    AUDIO_TYPES.iter().find(|(e, _)| *e == ext).map(|(_, mime)| *mime)
}

/// One song as the windows see it.
#[derive(Serialize, Clone, Debug)]
pub struct Track {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub track: Option<u32>,
    pub year: Option<u32>,
    pub duration: f64,
}

/// Reads the tags of a song; a file that cannot be read still gets a row (its file name).
pub fn parse_track(path: &Path) -> Track {
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let summary = tags::read_summary(path).unwrap_or_default();
    Track {
        path: path.to_string_lossy().into_owned(),
        title: if summary.title.is_empty() { name } else { summary.title },
        artist: if summary.artist.is_empty() { "Unknown artist".into() } else { summary.artist },
        album: summary.album,
        genre: summary.genre,
        track: summary.track,
        year: summary.year,
        duration: summary.duration,
    }
}

/// Every audio file below `dir`, sorted by path.
fn find_audio_files(dir: &str) -> Vec<PathBuf> {
    if dir.is_empty() {
        return Vec::new();
    }
    let mut files: Vec<PathBuf> = WalkDir::new(dir)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && audio_mime(e.path()).is_some())
        .map(|e| e.into_path())
        .collect();
    files.sort_by_cached_key(|p| p.to_string_lossy().to_lowercase());
    files
}

#[derive(Serialize, Clone)]
struct ScanStart {
    id: u64,
    dir: String,
    total: usize,
}

#[derive(Serialize, Clone)]
struct ScanBatch {
    id: u64,
    tracks: Vec<Track>,
    done: usize,
}

#[derive(Serialize)]
pub struct ScanResult {
    id: u64,
}

// ---------- Commands ----------

#[tauri::command]
pub fn library_source(app: AppHandle) -> String {
    lock(&app.state::<AppState>().settings).source_dir.clone()
}

/// Streams the library to the player window in batches (events `library:start`, `library:batch`).
/// A newer scan cancels an older one: both the events and the result carry the scan id.
#[tauri::command]
pub async fn library_scan(app: AppHandle) -> ScanResult {
    let state = app.state::<AppState>();
    let id = state.scan_id.fetch_add(1, Ordering::SeqCst) + 1;
    let stale = || app.state::<AppState>().scan_id.load(Ordering::SeqCst) != id;
    let dir = lock(&state.settings).source_dir.clone();

    let files = {
        let dir = dir.clone();
        tauri::async_runtime::spawn_blocking(move || find_audio_files(&dir)).await.unwrap_or_default()
    };
    if stale() {
        return ScanResult { id };
    }
    windows::emit_player(&app, "library:start", ScanStart { id, dir, total: files.len() });

    let mut done = 0;
    for chunk in files.chunks(BATCH) {
        let chunk = chunk.to_vec();
        let tracks = tauri::async_runtime::spawn_blocking(move || chunk.par_iter().map(|p| parse_track(p)).collect::<Vec<_>>())
            .await
            .unwrap_or_default();
        if stale() {
            break;
        }
        done += tracks.len();
        windows::emit_player(&app, "library:batch", ScanBatch { id, tracks, done });
    }
    ScanResult { id }
}

#[tauri::command]
pub async fn library_details(app: AppHandle, file: String) -> Vec<tags::DetailSection> {
    if !app.state::<AppState>().in_source(&file) {
        return Vec::new();
    }
    tauri::async_runtime::spawn_blocking(move || tags::read_details(Path::new(&file)).unwrap_or_default()).await.unwrap_or_default()
}

// ---------- File > Change source ----------

pub async fn change_source(app: AppHandle) {
    let Some(player) = windows::player(&app) else { return };
    let current = lock(&app.state::<AppState>().settings).source_dir.clone();
    let mut dialog = app.dialog().file().set_parent(&player);
    if !current.is_empty() {
        dialog = dialog.set_directory(current);
    }
    let (tx, rx) = oneshot::channel();
    dialog.pick_folder(move |picked| {
        let _ = tx.send(picked);
    });
    let Some(dir) = rx.await.ok().flatten().and_then(|p| p.into_path().ok()) else { return };

    let state = app.state::<AppState>();
    lock(&state.settings).source_dir = dir.to_string_lossy().into_owned();
    state.save_settings();
    windows::emit_player(&app, "library:reload", ());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_supported_extensions_are_audio() {
        assert_eq!(audio_mime(Path::new("a/b.MP3")), Some("audio/mpeg"));
        assert_eq!(audio_mime(Path::new("a/b.opus")), Some("audio/ogg"));
        assert_eq!(audio_mime(Path::new("a/b.flac")), Some("audio/flac"));
        assert_eq!(audio_mime(Path::new("a/b.M4A")), Some("audio/mp4"));
        assert_eq!(audio_mime(Path::new("a/b.wma")), None);
        assert_eq!(audio_mime(Path::new("a/b.txt")), None);
        assert_eq!(audio_mime(Path::new("a/b")), None);
    }

    #[test]
    fn unreadable_files_still_get_a_row() {
        let dir = std::env::temp_dir().join(format!("mp-lib-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/Broken Song.mp3"), b"not audio").unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        let files = find_audio_files(&dir.to_string_lossy());
        assert_eq!(files.len(), 1);
        let track = parse_track(&files[0]);
        assert_eq!((track.title.as_str(), track.artist.as_str(), track.duration), ("Broken Song", "Unknown artist", 0.0));
        std::fs::remove_dir_all(&dir).ok();
    }
}
