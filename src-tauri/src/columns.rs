//! The columns of the song list, kept in settings.json: the collapsed ones (the button in each column header) and the
//! ones switched off in View > Show columns (see menu.rs).

use crate::state::{lock, AppState};
use serde::Serialize;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
pub struct Columns {
    collapsed: Vec<String>,
    hidden: Vec<String>,
}

#[tauri::command]
pub fn columns_get(app: AppHandle) -> Columns {
    let state = app.state::<AppState>(); // kept in a variable: the lock borrows from it
    let settings = lock(&state.settings);
    Columns { collapsed: settings.collapsed_columns(), hidden: settings.hidden_columns() }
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
