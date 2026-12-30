//! Helpers shared by every window: creation defaults, events to the player window, modal behavior, focus.

use crate::{
    app_icon,
    settings::Mode,
    state::{lock, AppState},
};
use serde::Serialize;
use tauri::{
    window::Color, AppHandle, Emitter, Manager, PhysicalPosition, Runtime, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window, WindowEvent, Wry,
};

pub const PLAYER: &str = "player";
const BACKGROUND_NIGHT: Color = Color(14, 14, 16, 255); // = --bg of the dark palette in style.css
const BACKGROUND_DAY: Color = Color(246, 246, 248, 255); // = --bg of the light palette

fn background(night: bool) -> Color {
    if night { BACKGROUND_NIGHT } else { BACKGROUND_DAY }
}

fn window_theme(night: bool) -> Theme {
    if night { Theme::Dark } else { Theme::Light }
}

/// True when the dark interface is wanted right now: Dark mode, or System default with Windows set to dark.
pub fn is_night(app: &AppHandle) -> bool {
    let mode = lock(&app.state::<AppState>().settings).mode();
    match mode {
        Mode::Dark => true,
        Mode::Light => false,
        Mode::System => crate::native_menus::system_is_dark()
            .or_else(|| player(app).and_then(|w| w.theme().ok()).map(|t| t == Theme::Dark))
            .unwrap_or(true),
    }
}

/// The title bar theme a window is forced to; None lets it follow the system (System default).
fn forced_theme(mode: Mode, night: bool) -> Option<Theme> {
    (mode != Mode::System).then(|| window_theme(night))
}

/// Mode switched (or the app just started): window background (no flash while resizing), title bar and menus.
pub fn apply_mode(app: &AppHandle) {
    let mode = lock(&app.state::<AppState>().settings).mode();
    let night = is_night(app);
    app.state::<AppState>().night.store(night, std::sync::atomic::Ordering::SeqCst);
    crate::native_menus::apply(night);
    for win in app.webview_windows().values() {
        let _ = win.set_background_color(Some(background(night)));
        let _ = win.set_theme(forced_theme(mode, night));
    }
}

/// Windows changed its own theme: with System default the app follows (nothing happens in the other modes).
pub fn follow_system(app: &AppHandle) {
    let state = app.state::<AppState>();
    let system = lock(&state.settings).mode() == Mode::System;
    if system && is_night(app) != state.night.load(std::sync::atomic::Ordering::SeqCst) {
        crate::menu::send_theme(app);
    }
}

pub fn player(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(PLAYER)
}

/// Sends an event to the player window only.
pub fn emit_player<S: Serialize + Clone>(app: &AppHandle, event: &str, payload: S) {
    let _ = app.emit_to(PLAYER, event, payload);
}

/// A window builder with what every window shares: page, title, size, background and title bar of the current mode, accent color, icon, no browser shortcuts.
/// The accent and the mode are injected before the page runs, so the first paint already has them (see theme.js).
/// Windows are created hidden: each one shows itself when it is ready.
pub fn builder<'a>(app: &'a AppHandle, label: &str, page: &str, title: &str, width: f64, height: f64) -> WebviewWindowBuilder<'a, Wry, AppHandle> {
    let state = app.state::<AppState>();
    let (accent, theme, mode) = {
        let settings = lock(&state.settings);
        (settings.accent(), settings.theme_name(), settings.mode())
    };
    let night = is_night(app);
    let make = || {
        WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
            .data_directory(state.webview_dir.clone())
            .title(title)
            .inner_size(width, height)
            .background_color(background(night))
            .theme(forced_theme(mode, night))
            .initialization_script(format!("window.__ACCENT__ = '{accent}'; window.__NIGHT__ = {night};"))
            .browser_accelerator_keys(false) // F5, Ctrl+F, Ctrl+P... belong to the app
            .visible(false)
    };
    // The icon of the selected theme (app_icon.rs); without it the window keeps the icon of the program
    app_icon::window_icon(theme).and_then(|icon| make().icon(icon).ok()).unwrap_or_else(|| make())
}

/// Shows a helper window that is already open, or says it is not.
pub fn reveal_existing(app: &AppHandle, label: &str) -> bool {
    let Some(win) = app.get_webview_window(label) else { return false };
    let _ = win.unminimize();
    let _ = win.show();
    let _ = win.set_focus();
    true
}

/// Closes the window that sent the command (the pages cannot use window.close() in a webview).
#[tauri::command]
pub fn close_window(window: Window) {
    let _ = window.close();
}

// ---------- Focus ----------

/// When a helper window (Playlists, Queue, editor) closes, Windows may give the focus to whatever application is
/// behind the player. So the player takes it explicitly: once just before the window goes, once right after.
pub fn focus_player(app: &AppHandle) {
    if app.state::<AppState>().quitting.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    if let Some(win) = player(app).filter(|w| w.is_visible().unwrap_or(false)) {
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

pub fn return_focus_on_close(app: &AppHandle, win: &WebviewWindow) {
    let app = app.clone();
    win.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { .. } => focus_player(&app),
        WindowEvent::Destroyed => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { focus_player(&app) });
        }
        _ => {}
    });
}

// ---------- Modal windows ----------
// A modal window disables its parent while it is open. It is created hidden and shown once its page reports its
// size (a window that is disabled-parent AND hidden makes Windows hand the focus to another application).

pub fn center_over<R: Runtime>(parent: &WebviewWindow<R>, win: &WebviewWindow<R>) {
    if let (Ok(at), Ok(parent_size), Ok(size)) = (parent.outer_position(), parent.outer_size(), win.outer_size()) {
        let x = at.x + (parent_size.width as i32 - size.width as i32) / 2;
        let y = at.y + (parent_size.height as i32 - size.height as i32) / 2;
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }
}

pub fn show_modal(parent: &WebviewWindow, win: &WebviewWindow) {
    // Only a window that exists and is still hidden gets shown. If it is already visible, or already closed
    // (is_visible() returns an error then), do nothing: disabling the parent for a window that is gone would
    // leave the parent disabled forever (the "frozen window" bug).
    if !matches!(win.is_visible(), Ok(false)) {
        return;
    }
    center_over(parent, win);
    let _ = win.show();
    let _ = win.set_focus();
    let _ = parent.set_enabled(false);
}

/// Must run before the modal window closes, or Windows moves the focus to another application.
pub fn end_modal(parent: &WebviewWindow) {
    let _ = parent.set_enabled(true);
}

// ---------- Player window <-> mini-player ----------
// The player window and the mini-player are mutually exclusive: showing one closes/hides the other.

/// Shows the player window (closing the mini-player) and gives it the focus.
pub fn show_player(app: &AppHandle) {
    let Some(win) = player(app) else { return };
    let _ = win.unminimize();
    let _ = win.show();
    let _ = win.set_focus();
    crate::mini::close(app); // after showing the player: closing the mini-player with the player hidden and silent exits the app
}

/// Background mode only keeps the app alive for the music: when the mini-player goes away, the player window is
/// hidden and nothing plays, there is nothing left to come back to, so the app exits.
pub fn quit_if_idle(app: &AppHandle) {
    let playing = app.state::<AppState>().playing.load(std::sync::atomic::Ordering::SeqCst);
    let hidden = player(app).is_some_and(|w| !w.is_visible().unwrap_or(true));
    if hidden && !playing {
        quit(app);
    }
}

/// The mini-player's open button.
#[tauri::command]
pub fn player_show(app: AppHandle) {
    show_player(&app);
}

/// Exit for real (with background mode on, closing the window only hides it).
pub fn quit(app: &AppHandle) {
    app.state::<AppState>().quitting.store(true, std::sync::atomic::Ordering::SeqCst);
    app.exit(0);
}
