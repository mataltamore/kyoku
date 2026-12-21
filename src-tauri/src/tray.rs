//! The tray icon (background mode). Right click: a small menu (Show Kyoku, Exit). Clicks do nothing else:
//! closing the player window opens the mini-player, and the mini-player has a button to bring the player back.

use crate::{mini, state::lock, state::AppState};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager,
};

pub const ID: &str = "main";
pub const SHOW_ID: &str = "tray:show";
pub const EXIT_ID: &str = "tray:exit";

/// Creates or removes the tray icon to match the "background mode" setting.
pub fn update(app: &AppHandle) {
    let background = lock(&app.state::<AppState>().settings).close_to_tray;
    if !background {
        app.remove_tray_by_id(ID);
        crate::windows::show_player(app); // also closes the mini-player; never leaves a hidden window without a tray
    } else if app.tray_by_id(ID).is_none() {
        let _ = create(app);
    }
}

fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(app, &[&MenuItem::with_id(app, SHOW_ID, "Show Kyoku", true, None::<&str>)?, &MenuItem::with_id(app, EXIT_ID, "Exit", true, None::<&str>)?])?;
    TrayIconBuilder::with_id(ID)
        .icon(Image::from_bytes(include_bytes!("../icons/icon.png"))?)
        .tooltip("Kyoku")
        .menu(&menu)
        .show_menu_on_left_click(false) // left click does nothing; right click opens the menu
        .build(app)?;
    Ok(())
}
