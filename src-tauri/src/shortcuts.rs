//! Help > Keyboard shortcuts: a small window that lists every key of the app (the page is `shortcuts.html`).

use crate::{menu, windows};
use tauri::AppHandle;

/// Creates the window: call it off the main thread only (menu clicks already are, see `menu::on_event`).
pub fn open_window(app: &AppHandle) {
    if windows::reveal_existing(app, "shortcuts") {
        return;
    }
    let Some(player) = windows::player(app) else { return };
    let built = windows::builder(app, "shortcuts", "shortcuts.html", "Keyboard shortcuts", 560.0, 640.0)
        .min_inner_size(420.0, 320.0)
        .parent(&player)
        .and_then(|b| Ok(b.minimizable(false).menu(menu::helper_window_menu(app)?).build()?));
    if let Ok(win) = built {
        windows::return_focus_on_close(app, &win);
        windows::center_over(&player, &win);
        let _ = win.show();
    }
}
