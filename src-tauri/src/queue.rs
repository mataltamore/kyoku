//! The queue. The player window owns it (it decides what plays next) and mirrors it here,
//! so the View menu label and the Queue window can show it. Commands from the Queue window go straight to the player window.

use crate::{
    menu,
    state::{lock, AppState, QueueItem},
    windows,
};
use tauri::{AppHandle, Emitter, Manager};

const MAX_ITEMS: usize = 1000;

/// Creates the Queue window. Creating a window must never happen in a synchronous command or on the main thread:
/// on Windows that deadlocks the whole app (see `queue_open`).
pub fn open_window(app: &AppHandle) {
    if windows::reveal_existing(app, "queue") {
        return;
    }
    let Some(player) = windows::player(app) else { return };
    let built = windows::builder(app, "queue", "queue.html", "Queue", 420.0, 560.0).min_inner_size(320.0, 360.0).parent(&player).and_then(|b| Ok(b.minimizable(false).menu(menu::helper_window_menu(app)?).build()?));
    if let Ok(win) = built {
        windows::return_focus_on_close(app, &win);
        let _ = win.show();
    }
}

#[tauri::command]
pub fn queue_sync(app: AppHandle, list: Vec<QueueItem>) {
    let list: Vec<QueueItem> = list.into_iter().take(MAX_ITEMS).collect();
    *lock(&app.state::<AppState>().queue) = list.clone();
    let _ = app.emit("queue:changed", list);
    menu::refresh_counts(&app);
}

#[tauri::command]
pub fn queue_get(app: AppHandle) -> Vec<QueueItem> {
    lock(&app.state::<AppState>().queue).clone()
}

/// The "Queue: N" button. `async` on purpose: a synchronous command runs on the main thread, and creating a
/// window there deadlocks on Windows (the menu, the playlist and editor windows are all opened off the main thread too).
#[tauri::command]
pub async fn queue_open(app: AppHandle) {
    open_window(&app);
}
