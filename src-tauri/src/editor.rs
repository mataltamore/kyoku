//! The metadata editor window: a key | value table plus the cover. Saving is done here (tags.rs).

use crate::{
    menu,
    state::{lock, AppState},
    tags::{self, Cover},
    windows,
};
use base64::Engine;
use serde::Serialize;
use std::{collections::HashMap, path::PathBuf, time::Duration};
use tauri::{AppHandle, Manager, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::oneshot;

/// The song being edited and the cover chosen so far (not written until Confirm).
pub struct EditorSession {
    file: PathBuf,
    cover: Option<Cover>,
}

/// Creates the window: call it off the main thread only (async command or spawned task), see `queue::queue_open`.
pub fn open_window(app: &AppHandle, file: &str) {
    let state = app.state::<AppState>();
    if !state.in_source(file) {
        return;
    }
    if windows::reveal_existing(app, "editor") {
        return;
    }
    let Some(player) = windows::player(app) else { return };
    *lock(&state.editor) = Some(EditorSession { file: PathBuf::from(file), cover: None });

    let built = windows::builder(app, "editor", "editor.html", "Edit metadata", 560.0, 780.0)
        .min_inner_size(420.0, 520.0)
        .parent(&player)
        .and_then(|b| Ok(b.minimizable(false).menu(menu::helper_window_menu(app)?).build()?));
    let Ok(win) = built else { return };

    let (app_for_events, parent) = (app.clone(), player.clone());
    win.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { .. } => {
            windows::end_modal(&parent);
            windows::focus_player(&app_for_events);
        }
        WindowEvent::Destroyed => {
            *lock(&app_for_events.state::<AppState>().editor) = None;
            let _ = parent.set_focus();
        }
        _ => {}
    });
    windows::show_modal(&player, &win);
}

#[derive(Serialize)]
pub struct EditorData {
    name: String,
    dir: String,
    path: String,
    fields: Vec<tags::Field>,
}

#[tauri::command]
pub async fn editor_get(app: AppHandle) -> Option<EditorData> {
    let file = lock(&app.state::<AppState>().editor).as_ref()?.file.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let fields = tags::read_fields(&file).ok()?;
        Some(EditorData {
            name: file.file_name()?.to_string_lossy().into_owned(),
            dir: file.parent()?.to_string_lossy().into_owned(),
            path: file.to_string_lossy().into_owned(),
            fields,
        })
    })
    .await
    .ok()
    .flatten()
}

/// Lets the user choose a jpg/png. The image is kept until Confirm; the page gets a data URL to preview it.
#[tauri::command]
pub async fn editor_pick_cover(app: AppHandle, window: WebviewWindow) -> Option<String> {
    let (tx, rx) = oneshot::channel();
    app.dialog().file().set_parent(&window).add_filter("Images", &["jpg", "jpeg", "png"]).pick_file(move |picked| {
        let _ = tx.send(picked);
    });
    let path = rx.await.ok().flatten()?.into_path().ok()?;
    let data = tauri::async_runtime::spawn_blocking({ let p = path.clone(); move || std::fs::read(p) }).await.ok()?.ok()?;
    let mime = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) { "image/png" } else { "image/jpeg" };
    let preview = format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&data));
    if let Some(session) = lock(&app.state::<AppState>().editor).as_mut() {
        session.cover = Some(Cover { data, mime: mime.into() });
    }
    Some(preview)
}

#[derive(Serialize)]
pub struct SaveResult {
    ok: bool,
    error: String,
}

#[tauri::command]
pub async fn editor_save(app: AppHandle, window: WebviewWindow, values: HashMap<String, String>) -> SaveResult {
    let state = app.state::<AppState>();
    let (file, cover) = {
        let mut editor = lock(&state.editor);
        let Some(session) = editor.as_mut() else { return SaveResult { ok: false, error: "No file.".into() } };
        (session.file.clone(), session.cover.clone())
    };
    let path = file.to_string_lossy().into_owned();

    // Let the player release the file first, then rewrite it and let the player load it again
    windows::emit_player(&app, "player:release", serde_json::json!({ "path": path }));
    tokio::time::sleep(Duration::from_millis(300)).await;

    let target = file.clone();
    let written = tauri::async_runtime::spawn_blocking(move || tags::write(&target, &values, cover.as_ref())).await;
    let result = written.unwrap_or_else(|e| Err(e.to_string()));

    lock(&state.track_cache).remove(&file);
    crate::playlists::broadcast(&app); // an open playlist shows the new tags
    // Always refresh the row and let the player reload the file, even after a failure
    let track = crate::library::parse_track(&file);
    windows::emit_player(&app, "track:updated", serde_json::json!({ "path": path, "track": track }));

    match result {
        Ok(()) => {
            let _ = window.close();
            SaveResult { ok: true, error: String::new() }
        }
        Err(error) => SaveResult { ok: false, error },
    }
}

#[tauri::command]
pub fn editor_cancel(window: WebviewWindow) {
    let _ = window.close();
}
