//! Kyoku: a minimal, dark desktop music player (Tauri 2).
//!
//! The player window owns playback, the queue and the library view. This side owns everything that needs the
//! system: settings, the library scan, tags, playlists on disk, menus, the tray, the helper windows (Playlists, Queue,
//! metadata editor, name prompt, mini-player) and the media:// and cover:// protocols.
//!
//! Files: settings - state - library - tags - playlist_store - protocol - windows - menu - tray - app_icon
//!        - playlists - queue - editor - prompt - mini - power

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_icon;
mod columns;
mod editor;
mod library;
mod menu;
mod native_menus;
mod mini;
mod playlist_store;
mod playlists;
mod power;
mod prompt;
mod protocol;
mod queue;
mod settings;
mod shortcuts;
mod state;
mod tags;
mod tray;
mod update;
mod windows;

use state::{lock, AppState};
use std::sync::atomic::Ordering;
use tauri::{Manager, RunEvent, WindowEvent};

fn create_player_window(app: &tauri::AppHandle) -> tauri::Result<()> {
    let win = windows::builder(app, windows::PLAYER, "index.html", "Kyoku", 1100.0, 700.0)
        .min_inner_size(360.0, 400.0)
        .menu(menu::build(app)?)
        .visible(true)
        .build()?;

    let app = app.clone();
    let window = win.clone();
    win.on_window_event(move |event| match event {
        // With "keep running in background" on, closing hides the window and opens the mini-player (the tray icon stays).
        // The mini-player is a new window: it must be created off the main thread, which this handler runs on.
        WindowEvent::CloseRequested { api, .. } => {
            let state = app.state::<AppState>();
            // Background mode needs the setting, the tray icon (the way back) and a song playing; otherwise closing the window quits.
            let background = lock(&state.settings).close_to_tray && app.tray_by_id(tray::ID).is_some() && state.playing.load(Ordering::SeqCst);
            if background && !state.quitting.load(Ordering::SeqCst) {
                api.prevent_close();
                let _ = window.hide();
                let app = app.clone();
                tauri::async_runtime::spawn(async move { mini::open(&app) });
            }
        }
        // Windows switched between dark and light: with Mode > System default the whole app follows
        WindowEvent::ThemeChanged(_) => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { windows::follow_system(&app) });
        }
        WindowEvent::Destroyed => windows::quit(&app),
        _ => {}
    });
    Ok(())
}

fn main() {
    let builder = tauri::Builder::default()
        // Starting the app again (e.g. from the desktop shortcut) shows the hidden window
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| windows::show_player(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init());

    protocol::register(builder)
        .setup(|app| {
            let paths = app.path();
            app.manage(AppState::new(paths.data_dir()?.join(state::DATA_FOLDER), paths.local_data_dir()?.join(state::DATA_FOLDER)));
            create_player_window(app.handle())?;
            windows::apply_mode(app.handle()); // after the window exists: the menus then follow the color mode, not the system theme
            tray::update(app.handle());
            Ok(())
        })
        .on_menu_event(|app, event| menu::on_event(app, event.id().as_ref()))
        .invoke_handler(tauri::generate_handler![
            windows::close_window,
            windows::player_show,
            library::library_source,
            library::library_scan,
            library::library_details,
            menu::set_selection,
            menu::show_row_menu,
            menu::library_view,
            menu::menu_shortcut,
            columns::columns_get,
            columns::columns_set,
            power::set_playing,
            queue::queue_sync,
            queue::queue_get,
            queue::queue_open,
            playlists::playlists_list,
            playlists::playlist_get,
            playlists::playlists_songs,
            playlists::playlist_new,
            playlists::playlist_rename,
            playlists::playlist_delete,
            playlists::playlist_remove_song,
            playlists::playlist_move_song,
            playlists::playlist_move,
            playlists::playlist_play,
            playlists::playlist_from_list,
            update::update_report,
            update::about_info,
            update::about_open,
            prompt::prompt_init,
            prompt::prompt_resize,
            prompt::prompt_submit,
            prompt::prompt_cancel,
            editor::editor_get,
            editor::editor_pick_cover,
            editor::editor_save,
            editor::editor_cancel,
            mini::mini_resize,
            mini::mini_exit,
            mini::mini_drag,
        ])
        .build(tauri::generate_context!())
        .expect("error while building the application")
        .run(|app, event| {
            if let RunEvent::ExitRequested { .. } = event {
                app.state::<AppState>().quitting.store(true, Ordering::SeqCst);
            }
        });
}
