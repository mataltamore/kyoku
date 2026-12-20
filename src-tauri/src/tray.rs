//! The tray icon (background mode). Right click: small menu. Left click: mini-player. Double left click: the player window.

use crate::{mini, state::AppState, windows};
use std::{
    sync::atomic::Ordering,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

const ID: &str = "main";
pub const SHOW_ID: &str = "tray:show";
pub const EXIT_ID: &str = "tray:exit";

/// A double click arrives as click + double-click (+ a trailing click on Windows): wait a little so that
/// only a real single click opens the mini-player.
const SINGLE_CLICK_WAIT: Duration = Duration::from_millis(300);
const TRAILING_CLICK_MS: u64 = 500;

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Creates or removes the tray icon to match the "background mode" setting.
pub fn update(app: &AppHandle) {
    let state = app.state::<AppState>();
    let background = crate::state::lock(&state.settings).close_to_tray;
    if !background {
        state.tray_click_seq.fetch_add(1, Ordering::SeqCst); // cancels a pending single click
        app.remove_tray_by_id(ID);
        mini::close(app);
        return;
    }
    if app.tray_by_id(ID).is_none() {
        let _ = create(app);
    }
}

fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(app, &[&MenuItem::with_id(app, SHOW_ID, "Show Music Player", true, None::<&str>)?, &MenuItem::with_id(app, EXIT_ID, "Exit", true, None::<&str>)?])?;
    TrayIconBuilder::with_id(ID)
        .icon(Image::from_bytes(include_bytes!("../icons/icon.png"))?)
        .tooltip("Music Player - click: mini player, double click: open the player")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => single_click(tray.app_handle()),
            TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => double_click(tray.app_handle()),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

fn single_click(app: &AppHandle) {
    let state = app.state::<AppState>();
    if now_ms().saturating_sub(state.tray_double_click_ms.load(Ordering::SeqCst)) < TRAILING_CLICK_MS {
        return;
    }
    let seq = state.tray_click_seq.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SINGLE_CLICK_WAIT).await;
        if app.state::<AppState>().tray_click_seq.load(Ordering::SeqCst) == seq {
            mini::toggle(&app);
        }
    });
}

fn double_click(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.tray_click_seq.fetch_add(1, Ordering::SeqCst);
    state.tray_double_click_ms.store(now_ms(), Ordering::SeqCst);
    windows::show_player(app);
}
