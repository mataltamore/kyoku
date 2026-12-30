//! Playlists: the Playlists window, the commands behind it, and creating playlists from other windows.
//! The data itself is kept by `playlist_store.rs`; playing a playlist is done by the player window (through its queue).

use crate::{
    library::{parse_track, Track},
    menu, prompt,
    prompt::{Spec, Validate},
    state::{lock, AppState},
    windows,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

const PARSE_BATCH: usize = 16;

/// Tells every window that playlists changed, and refreshes the "Playlists (N)" menu label.
pub fn broadcast(app: &AppHandle) {
    let list = lock(&app.state::<AppState>().playlists).list();
    let _ = app.emit("playlists:changed", list);
    menu::refresh_counts(app);
}

/// Creates the window: call it off the main thread only (async command or spawned task), see `queue::queue_open`.
pub fn open_window(app: &AppHandle) {
    if windows::reveal_existing(app, "playlists") {
        return;
    }
    let Some(player) = windows::player(app) else { return };
    let built = windows::builder(app, "playlists", "playlists.html", "Playlists", 820.0, 560.0)
        .min_inner_size(560.0, 360.0)
        .parent(&player)
        .and_then(|b| Ok(b.minimizable(false).menu(menu::helper_window_menu(app)?).build()?));
    if let Ok(win) = built {
        windows::return_focus_on_close(app, &win);
        let _ = win.show();
    }
}

/// Asks for a name, then creates a playlist holding `songs`. Returns the new id, or None when cancelled.
pub async fn create_with_prompt(app: &AppHandle, parent: &WebviewWindow, songs: Vec<String>, suggestion: &str) -> Option<String> {
    let spec = Spec::name("New playlist", "Create", suggestion, Validate::NewPlaylist);
    let name = prompt::ask(app, parent, spec).await?;
    let id = lock(&app.state::<AppState>().playlists).create(&name, songs).id;
    broadcast(app);
    Some(id)
}

pub fn add_songs(app: &AppHandle, id: &str, paths: Vec<String>) {
    let state = app.state::<AppState>();
    let paths: Vec<String> = paths.into_iter().filter(|p| state.in_source(p)).collect();
    if lock(&state.playlists).add_songs(id, &paths) > 0 {
        broadcast(app);
    }
}

// ---------- Song info for the Playlists window ----------

#[derive(Serialize, Clone)]
pub struct PlaylistTrack {
    path: String,
    title: String,
    artist: String,
    duration: f64,
    /// Not in the current library (outside the source folder, or deleted).
    missing: bool,
}

fn track_info(app: &AppHandle, path: &str) -> PlaylistTrack {
    let state = app.state::<AppState>();
    if !state.in_source(path) || !Path::new(path).is_file() {
        let title = Path::new(path).file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        return PlaylistTrack { path: path.into(), title, artist: String::new(), duration: 0.0, missing: true };
    }
    let cached = lock(&state.track_cache).get(&PathBuf::from(path)).cloned();
    let track: Track = cached.unwrap_or_else(|| {
        let parsed = parse_track(Path::new(path));
        lock(&state.track_cache).insert(PathBuf::from(path), parsed.clone());
        parsed
    });
    PlaylistTrack { path: track.path, title: track.title, artist: track.artist, duration: track.duration, missing: false }
}

#[derive(Serialize)]
pub struct PlaylistView {
    id: String,
    name: String,
    tracks: Vec<PlaylistTrack>,
}

// ---------- Commands ----------

#[tauri::command]
pub fn playlists_list(app: AppHandle) -> Vec<crate::playlist_store::Summary> {
    lock(&app.state::<AppState>().playlists).list()
}

/// A playlist with the paths of its songs (no tags read): what the player window needs for the Playlists view.
#[derive(Serialize)]
pub struct PlaylistSongs {
    id: String,
    name: String,
    songs: Vec<String>,
}

#[tauri::command]
pub fn playlists_songs(app: AppHandle) -> Vec<PlaylistSongs> {
    let state = app.state::<AppState>();
    let store = lock(&state.playlists);
    store
        .list()
        .into_iter()
        .filter_map(|s| store.get(&s.id).map(|p| PlaylistSongs { id: p.id.clone(), name: p.name.clone(), songs: p.songs.clone() }))
        .collect()
}

#[tauri::command]
pub async fn playlist_get(app: AppHandle, id: String) -> Option<PlaylistView> {
    let (name, songs) = {
        let state = app.state::<AppState>();
        let store = lock(&state.playlists);
        let playlist = store.get(&id)?;
        (playlist.name.clone(), playlist.songs.clone())
    };
    let tracks = tauri::async_runtime::spawn_blocking(move || {
        use rayon::prelude::*;
        songs.chunks(PARSE_BATCH).flat_map(|chunk| chunk.par_iter().map(|p| track_info(&app, p)).collect::<Vec<_>>()).collect::<Vec<_>>()
    })
    .await
    .ok()?;
    Some(PlaylistView { id, name, tracks })
}

#[tauri::command]
pub async fn playlist_new(app: AppHandle, window: WebviewWindow) -> Option<String> {
    create_with_prompt(&app, &window, Vec::new(), "").await
}

#[tauri::command]
pub async fn playlist_rename(app: AppHandle, window: WebviewWindow, id: String) -> bool {
    let current = lock(&app.state::<AppState>().playlists).get(&id).map(|p| p.name.clone());
    let Some(current) = current else { return false };
    let spec = Spec::name("Rename playlist", "Rename", &current, Validate::RenamePlaylist(id.clone()));
    let Some(name) = prompt::ask(&app, &window, spec).await else { return false };
    lock(&app.state::<AppState>().playlists).rename(&id, &name);
    broadcast(&app);
    true
}

#[tauri::command]
pub async fn playlist_delete(app: AppHandle, window: WebviewWindow, id: String) -> bool {
    let name = lock(&app.state::<AppState>().playlists).get(&id).map(|p| p.name.clone());
    let Some(name) = name else { return false };
    let label = format!("Delete the playlist \"{name}\"?");
    if !prompt::confirm(&app, &window, "Delete playlist", label, "The songs themselves are not deleted.", "Delete").await {
        return false;
    }
    lock(&app.state::<AppState>().playlists).remove(&id);
    broadcast(&app);
    true
}

#[tauri::command]
pub fn playlist_remove_song(app: AppHandle, id: String, index: usize) {
    if lock(&app.state::<AppState>().playlists).remove_song(&id, index) {
        broadcast(&app);
    }
}

/// Drag and drop in the Playlists window: the playlist at `from` is dropped at position `to` in the list.
#[tauri::command]
pub fn playlist_move(app: AppHandle, from: usize, to: usize) {
    if lock(&app.state::<AppState>().playlists).move_playlist(from, to) {
        broadcast(&app);
    }
}

/// Drag and drop in the Playlists window: the song at `from` is dropped at position `to`.
#[tauri::command]
pub fn playlist_move_song(app: AppHandle, id: String, from: usize, to: usize) {
    if lock(&app.state::<AppState>().playlists).move_song(&id, from, to) {
        broadcast(&app);
    }
}

#[derive(Deserialize)]
pub struct PlayCommand {
    id: String,
    start: Option<usize>,
    /// "play" (default) | "shuffle" | "queue"
    mode: Option<String>,
}

#[derive(Serialize, Clone)]
struct PlayRequest {
    paths: Vec<String>,
    mode: String,
}

/// Playing a playlist: the player window puts the songs in its queue.
#[tauri::command]
pub fn playlist_play(app: AppHandle, command: PlayCommand) {
    let state = app.state::<AppState>();
    let songs = lock(&state.playlists).get(&command.id).map(|p| p.songs.clone());
    let Some(songs) = songs else { return };
    let paths: Vec<String> = songs.into_iter().skip(command.start.unwrap_or(0)).filter(|p| state.in_source(p) && Path::new(p).is_file()).collect();
    let mode = match command.mode.as_deref() {
        Some(m @ ("shuffle" | "queue")) => m.to_string(),
        _ => "play".to_string(),
    };
    if !paths.is_empty() {
        windows::emit_player(&app, "playlist:play", PlayRequest { paths, mode });
    }
}

#[derive(Deserialize)]
pub struct FromList {
    name: Option<String>,
    paths: Vec<String>,
}

/// Advanced search > Create playlist: the songs currently shown, in the shown order.
#[tauri::command]
pub async fn playlist_from_list(app: AppHandle, payload: FromList) {
    let paths: Vec<String> = payload.paths.into_iter().filter(|p| app.state::<AppState>().in_source(p)).collect();
    let Some(player) = windows::player(&app) else { return };
    if !paths.is_empty() {
        let suggestion: String = payload.name.unwrap_or_default().chars().take(80).collect();
        create_with_prompt(&app, &player, paths, &suggestion).await;
    }
}
