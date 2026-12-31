//! The collapsed columns of the song list (the button in each column header): kept in settings.json.

use crate::state::{lock, AppState};
use tauri::{AppHandle, Manager};

#[tauri::command]
pub fn columns_get(app: AppHandle) -> Vec<String> {
    lock(&app.state::<AppState>().settings).collapsed_columns()
}

#[tauri::command]
pub fn columns_set(app: AppHandle, collapsed: Vec<String>) {
    let state = app.state::<AppState>();
    {
        let mut settings = lock(&state.settings);
        settings.collapsed_columns = collapsed;
        settings.collapsed_columns = settings.collapsed_columns(); // only known names, in column order
    }
    state.save_settings();
}
