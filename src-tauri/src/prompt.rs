//! A small modal window for asking a name (`input: true`) or confirming something (`input: false`).
//! The page measures itself and reports its height (prompt_resize), so the window is never too tall.

use crate::{
    state::{lock, AppState},
    windows,
};
use serde::Serialize;
use std::{sync::atomic::Ordering, time::Duration};
use tauri::{AppHandle, LogicalSize, Manager, WebviewWindow, WindowEvent};
use tokio::sync::oneshot;

const WIDTH: f64 = 420.0;

/// How a typed name is checked before the window accepts it.
pub enum Validate {
    Nothing,
    NewPlaylist,
    RenamePlaylist(String),
}

pub struct Spec {
    pub title: String,
    pub label: String,
    pub value: String,
    pub confirm: String,
    pub detail: String,
    pub input: bool,
    pub validate: Validate,
}

impl Spec {
    pub fn name(title: &str, confirm: &str, value: &str, validate: Validate) -> Self {
        Self { title: title.into(), label: "Playlist name".into(), value: value.into(), confirm: confirm.into(), detail: String::new(), input: true, validate }
    }
}

pub struct PromptSession {
    spec: Spec,
    parent: String,
    answer: Option<oneshot::Sender<Option<String>>>,
}

/// What the prompt page needs to draw itself.
#[derive(Serialize)]
pub struct PromptInit {
    title: String,
    label: String,
    value: String,
    confirm: String,
    detail: String,
    input: bool,
}

#[derive(Serialize)]
pub struct Submitted {
    ok: bool,
    error: String,
}

/// Opens the window over `parent` and waits. Returns the typed name (or an empty text for a confirmation),
/// or None when the window was cancelled or closed.
pub async fn ask(app: &AppHandle, parent: &WebviewWindow, spec: Spec) -> Option<String> {
    let state = app.state::<AppState>();
    let label = format!("prompt-{}", state.prompt_seq.fetch_add(1, Ordering::SeqCst) + 1);
    let (tx, rx) = oneshot::channel();
    let title = spec.title.clone();
    lock(&state.prompts).insert(label.clone(), PromptSession { spec, parent: parent.label().to_string(), answer: Some(tx) });

    let built = windows::builder(app, &label, "prompt.html", &title, WIDTH, 150.0)
        .parent(parent)
        .and_then(|b| Ok(b.resizable(false).minimizable(false).maximizable(false).build()?));
    let Ok(win) = built else {
        lock(&state.prompts).remove(&label);
        return None;
    };

    // The page asks for the exact height, then the window is shown. If the page never reports, show it anyway.
    let (fallback_app, fallback_label, fallback_parent) = (app.clone(), label.clone(), parent.clone());
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1500)).await;
        // The prompt may have been answered and closed during these 1.5 seconds: then there is nothing to show
        let still_open = lock(&fallback_app.state::<AppState>().prompts).contains_key(&fallback_label);
        if let (true, Some(win)) = (still_open, fallback_app.get_webview_window(&fallback_label)) {
            windows::show_modal(&fallback_parent, &win);
        }
    });

    let (parent_for_close, app_for_close, label_for_close) = (parent.clone(), app.clone(), label.clone());
    win.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { .. } => {
            windows::end_modal(&parent_for_close);
            windows::focus_player(&app_for_close);
        }
        WindowEvent::Destroyed => {
            lock(&app_for_close.state::<AppState>().prompts).remove(&label_for_close); // dropping the sender answers None
            windows::end_modal(&parent_for_close); // safety net: the parent can never stay disabled
            let _ = parent_for_close.set_focus();
        }
        _ => {}
    });
    rx.await.ok().flatten()
}

/// Asks for a yes/no confirmation. `confirm` is the text of the confirming button.
pub async fn confirm(app: &AppHandle, parent: &WebviewWindow, title: &str, label: String, detail: &str, confirm: &str) -> bool {
    let spec = Spec { title: title.into(), label, value: String::new(), confirm: confirm.into(), detail: detail.into(), input: false, validate: Validate::Nothing };
    ask(app, parent, spec).await.is_some()
}

// ---------- Commands (called by prompt.html) ----------

#[tauri::command]
pub fn prompt_init(app: AppHandle, window: WebviewWindow) -> Option<PromptInit> {
    let state = app.state::<AppState>();
    let prompts = lock(&state.prompts);
    let spec = &prompts.get(window.label())?.spec;
    Some(PromptInit { title: spec.title.clone(), label: spec.label.clone(), value: spec.value.clone(), confirm: spec.confirm.clone(), detail: spec.detail.clone(), input: spec.input })
}

#[tauri::command]
pub fn prompt_resize(app: AppHandle, window: WebviewWindow, height: f64) {
    let parent = lock(&app.state::<AppState>().prompts).get(window.label()).map(|s| s.parent.clone());
    let _ = window.set_size(LogicalSize::new(WIDTH, height.ceil().clamp(90.0, 400.0)));
    if let Some(parent) = parent.and_then(|label| app.get_webview_window(&label)) {
        windows::show_modal(&parent, &window);
    }
}

#[tauri::command]
pub fn prompt_submit(app: AppHandle, window: WebviewWindow, value: String) -> Submitted {
    let state = app.state::<AppState>();
    let name = value.trim().to_string();
    let mut prompts = lock(&state.prompts);
    let Some(session) = prompts.get_mut(window.label()) else { return Submitted { ok: false, error: String::new() } };

    let error = if session.spec.input {
        let playlists = lock(&state.playlists);
        match &session.spec.validate {
            Validate::Nothing => None,
            Validate::NewPlaylist => playlists.validate_name(&name, None),
            Validate::RenamePlaylist(id) => playlists.validate_name(&name, Some(id)),
        }
    } else {
        None
    };
    if let Some(error) = error {
        return Submitted { ok: false, error };
    }

    let answer = if session.spec.input { name } else { String::new() };
    if let Some(tx) = session.answer.take() {
        let _ = tx.send(Some(answer));
    }
    let parent = session.parent.clone();
    drop(prompts);
    if let Some(parent) = app.get_webview_window(&parent) {
        windows::end_modal(&parent);
    }
    let _ = window.close();
    Submitted { ok: true, error: String::new() }
}

#[tauri::command]
pub fn prompt_cancel(window: WebviewWindow) {
    let _ = window.close(); // CloseRequested re-enables the parent; Destroyed answers None
}
