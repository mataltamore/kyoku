//! The mini-player: a small frameless window in the bottom right corner, always on top. It opens when the player window
//! is closed in background mode, and its open button brings the player window back (windows::show_player).
//! Its close button exits the whole app (the tray icon too); its open button brings the player window back instead.
//! The audio lives in the player window: it publishes what the mini-player shows (only while it is open, see
//! `mini:active`) and executes the mini-player's commands. Both travel as events between the two windows.

use crate::{state::lock, state::AppState, windows};
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, WebviewWindow, WindowEvent};

const LABEL: &str = "mini";
const WIDTH: f64 = 380.0;
const MARGIN: f64 = 12.0;
const FIRST_HEIGHT: f64 = 260.0;

pub fn close(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.close();
    }
}

/// Hides the player window and opens the mini-player. Creates a window: call it off the main thread only
/// (a spawned task, see `queue::queue_open`).
pub fn open(app: &AppHandle) {
    // The mini-player belongs to background mode only: without it nothing is hidden and nothing opens.
    if !lock(&app.state::<AppState>().settings).close_to_tray || app.get_webview_window(LABEL).is_some() {
        return;
    }
    if let Some(player) = windows::player(app) {
        let _ = player.hide(); // the music keeps playing in the background
    }
    let built = windows::builder(app, LABEL, "mini.html", "Kyoku mini", WIDTH, FIRST_HEIGHT)
        .decorations(false)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false) // shown without stealing the focus from what you are doing
        .build();
    let Ok(win) = built else { return };

    let app_for_events = app.clone();
    win.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            windows::emit_player(&app_for_events, "mini:active", false); // the player stops publishing
        }
    });

    // The page reports its height (mini_resize); if it never does, show the window anyway
    let fallback = win.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        if !fallback.is_visible().unwrap_or(true) {
            place(&fallback, FIRST_HEIGHT);
        }
    });
}

/// First call: bottom right corner of the screen where the cursor is, just above the taskbar, then show.
/// Later calls (the page changed height): keep the bottom edge where it is.
fn place(win: &WebviewWindow, height: f64) {
    let height = height.ceil().clamp(120.0, 600.0);
    let scale = win.scale_factor().unwrap_or(1.0);
    let old_bottom = win.outer_position().ok().zip(win.outer_size().ok()).map(|(p, s)| p.y + s.height as i32);
    let _ = win.set_size(LogicalSize::new(WIDTH, height));
    let (w_px, h_px) = ((WIDTH * scale).round() as i32, (height * scale).round() as i32);

    if win.is_visible().unwrap_or(false) {
        if let (Some(bottom), Ok(at)) = (old_bottom, win.outer_position()) {
            let _ = win.set_position(PhysicalPosition::new(at.x, bottom - h_px));
        }
        return;
    }
    let monitor = win
        .cursor_position()
        .ok()
        .and_then(|c| win.monitor_from_point(c.x, c.y).ok().flatten())
        .or_else(|| win.primary_monitor().ok().flatten());
    if let Some(monitor) = monitor {
        let area = monitor.work_area();
        let margin = (MARGIN * monitor.scale_factor()).round() as i32;
        let x = area.position.x + area.size.width as i32 - w_px - margin;
        let y = area.position.y + area.size.height as i32 - h_px - margin;
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }
    let _ = win.show();
}

/// The mini-player's close button: the app exits, even with the tray icon on.
#[tauri::command]
pub fn mini_exit(window: WebviewWindow) {
    if window.label() == LABEL {
        windows::quit(window.app_handle());
    }
}

#[tauri::command]
pub fn mini_resize(window: WebviewWindow, height: f64) {
    if window.label() == LABEL {
        place(&window, height);
    }
}

/// The mini-player has no title bar: its page starts a window drag when an empty area is pressed.
#[tauri::command]
pub fn mini_drag(window: WebviewWindow) {
    if window.label() == LABEL {
        let _ = window.start_dragging();
    }
}
