//! The menu bar (player window only), the row context menu, and what each menu item does.
//! Items whose text or state changes are kept in `MenuHandles` and updated in place; the menu is built once.
//! Menu item ids are "area:action"; the row menu uses "row:..." and the tray menu "tray:...".

use crate::{
    app_icon, editor, library, playlists, queue,
    settings::{COLUMNS, LIBRARY_VIEWS, MODES, THEMES},
    state::{lock, AppState},
    shortcuts, tray, update, windows,
};
use serde::Serialize;
use std::path::Path;
use tauri::{
    menu::{CheckMenuItem, ContextMenu, Menu, MenuBuilder, MenuItem, MenuItemBuilder, Submenu, SubmenuBuilder},
    AppHandle, Emitter, Manager, WebviewWindow, Wry,
};
use tauri_plugin_opener::OpenerExt;

type Item = MenuItem<Wry>;

#[derive(Clone)]
pub struct MenuHandles {
    edit: Item,
    file: Submenu<Wry>,
    metadata_check: CheckMenuItem<Wry>,
    queue: Item,
    playlists: Item,
    background: CheckMenuItem<Wry>,
    minimize: Item,
    close: Item,
    themes: Vec<(&'static str, CheckMenuItem<Wry>)>,
    modes: Vec<(&'static str, CheckMenuItem<Wry>)>,
    views: Vec<(&'static str, CheckMenuItem<Wry>)>,
    columns: Vec<(&'static str, CheckMenuItem<Wry>)>,
}

fn item(app: &AppHandle, id: &str, text: &str, accelerator: Option<&str>) -> tauri::Result<Item> {
    let mut builder = MenuItemBuilder::with_id(id, text);
    if let Some(keys) = accelerator {
        builder = builder.accelerator(keys);
    }
    builder.build(app)
}

const EDIT_ID: &str = "file:edit";

/// Builds the menu bar and remembers the items that change later.
pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let state = app.state::<AppState>();
    let (background, theme, editing, mode, library_view, hidden_columns) = {
        let settings = lock(&state.settings);
        (settings.close_to_tray, settings.theme_name(), settings.metadata_editing, settings.mode().name(), settings.library_view(), settings.hidden_columns())
    };

    // File > Edit metadata: only in the menu while metadata editing is switched on, enabled only while a row is selected
    let edit = item(app, EDIT_ID, "Edit metadata", Some("CmdOrCtrl+E"))?;
    edit.set_enabled(lock(&state.selected).is_some())?;
    let metadata_check = CheckMenuItem::with_id(app, "pref:metadata", "Enable metadata editing", true, editing, None::<&str>)?;
    let queue = item(app, "view:queue", &format!("Queue ({})", lock(&state.queue).len()), Some("CmdOrCtrl+Shift+Q"))?;
    let playlists = item(app, "view:playlists", &format!("Playlists ({})", lock(&state.playlists).len()), Some("CmdOrCtrl+Shift+P"))?;
    let background_item = CheckMenuItem::with_id(app, "view:background", "Enable tray (keep running in background)", true, background, None::<&str>)?;
    // File > Minimize window / Close window: plain items (role items ignore `enabled`), only active in background mode
    let minimize = item(app, "file:minimize", "Minimize window", Some("CmdOrCtrl+M"))?;
    let close = item(app, "file:close", "Close window", Some("CmdOrCtrl+W"))?;
    minimize.set_enabled(background)?;
    close.set_enabled(background)?;

    let themes: Vec<(&'static str, CheckMenuItem<Wry>)> = THEMES
        .iter()
        .map(|(name, _)| {
            let label = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
            CheckMenuItem::with_id(app, format!("theme:{name}"), label, true, *name == theme, None::<&str>).map(|i| (*name, i))
        })
        .collect::<tauri::Result<_>>()?;
    let mut theme_menu = SubmenuBuilder::new(app, "Theme");
    for (_, theme_item) in &themes {
        theme_menu = theme_menu.item(theme_item);
    }
    let theme_menu = theme_menu.build()?;
    let modes: Vec<(&'static str, CheckMenuItem<Wry>)> = MODES
        .iter()
        .map(|(name, label)| CheckMenuItem::with_id(app, format!("mode:{name}"), *label, true, *name == mode, None::<&str>).map(|i| (*name, i)))
        .collect::<tauri::Result<_>>()?;
    let mut mode_menu = SubmenuBuilder::new(app, "Mode");
    for (_, mode_item) in &modes {
        mode_menu = mode_menu.item(mode_item);
    }
    let mode_menu = mode_menu.build()?;
    let views: Vec<(&'static str, CheckMenuItem<Wry>)> = LIBRARY_VIEWS
        .iter()
        .zip(["CmdOrCtrl+1", "CmdOrCtrl+2", "CmdOrCtrl+3"]) // Songs, Albums, Playlists
        .map(|((name, label), key)| CheckMenuItem::with_id(app, format!("libview:{name}"), *label, true, *name == library_view, Some(key)).map(|i| (*name, i)))
        .collect::<tauri::Result<_>>()?;
    let mut view_menu = SubmenuBuilder::new(app, "Show library as");
    for (_, view_item) in &views {
        view_menu = view_menu.item(view_item);
    }
    let view_menu = view_menu.build()?;
    // View > Show columns: a check mark per column of the song list (the title always shows)
    let columns: Vec<(&'static str, CheckMenuItem<Wry>)> = COLUMNS
        .iter()
        .map(|name| CheckMenuItem::with_id(app, format!("col:{name}"), column_label(name), true, !hidden_columns.iter().any(|h| h == name), None::<&str>).map(|i| (*name, i)))
        .collect::<tauri::Result<_>>()?;
    let mut columns_menu = SubmenuBuilder::new(app, "Show columns");
    for (_, column_item) in &columns {
        columns_menu = columns_menu.item(column_item);
    }
    let columns_menu = columns_menu.build()?;

    let mut file = SubmenuBuilder::new(app, "File")
        .item(&item(app, "file:source", "Change source", Some("CmdOrCtrl+O"))?)
        .item(&item(app, "file:reload", "Reload player", Some("CmdOrCtrl+R"))?)
        .separator()
        .item(&item(app, "file:settings", "Show settings file", None)?)
        .item(&item(app, "file:playlists", "Show playlists file", None)?);
    if editing {
        file = file.item(&edit); // right under "Show playlists file" (see refresh_settings)
    }
    let file = file
        .separator()
        .item(&minimize)
        .item(&close)
        .item(&item(app, "file:exit", "Exit", Some("CmdOrCtrl+Q"))?)
        .build()?;
    let view = SubmenuBuilder::new(app, "View")
        .item(&view_menu)
        .item(&columns_menu)
        .separator()
        .item(&queue)
        .item(&playlists)
        .build()?;
    let help = help_menu(app)?;
    // Appearance first (mode, theme), then the two switches (tray, metadata editing)
    let preferences = SubmenuBuilder::new(app, "Preferences")
        .item(&mode_menu)
        .item(&theme_menu)
        .separator()
        .item(&background_item)
        .item(&metadata_check)
        .build()?;

    *lock(&state.menu) = Some(MenuHandles { edit, file: file.clone(), metadata_check, queue, playlists, background: background_item, minimize, close, themes, modes, views, columns });
    MenuBuilder::new(app).item(&file).item(&view).item(&preferences).item(&help).build()
}

// ---------- Menu of the helper windows (Playlists, Queue, Metadata editor) ----------

/// Help menu, the same in every window that has a menu bar (each menu needs its own items).
fn help_menu(app: &AppHandle) -> tauri::Result<Submenu<Wry>> {
    SubmenuBuilder::new(app, "Help")
        .item(&item(app, "help:shortcuts", "Keyboard shortcuts", Some("F1"))?)
        .item(&item(app, "help:devtools", "Toggle developer tools", Some("F12"))?)
        .separator()
        .item(&item(app, "help:about", "About Kyoku", None)?)
        .item(&item(app, "help:update", "Check for updates", None)?)
        .build()
}

/// The menu bar of the helper windows (Playlists, Queue, metadata editor, About, Keyboard shortcuts): File > Close window, and the Help menu.
pub fn helper_window_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let file = SubmenuBuilder::new(app, "File").item(&item(app, "win:close", "Close window", Some("CmdOrCtrl+W"))?).build()?;
    MenuBuilder::new(app).item(&file).item(&help_menu(app)?).build()
}

/// The window the user is working in (a menu click does not say which window's menu it came from).
fn focused_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.webview_windows().into_values().find(|w| w.is_focused().unwrap_or(false))
}

// ---------- Keeping labels and states current ----------

/// A copy of the handles (they are cheap references). Menu items are changed on the main thread, so the lock
/// must never be held while calling them: a command on the main thread that needs the lock would wait forever.
fn handles(app: &AppHandle) -> Option<MenuHandles> {
    lock(&app.state::<AppState>().menu).clone()
}

/// "Queue (N)" and "Playlists (N)".
pub fn refresh_counts(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (queued, playlists) = (lock(&state.queue).len(), lock(&state.playlists).len());
    if let Some(handles) = handles(app) {
        let _ = handles.queue.set_text(format!("Queue ({queued})"));
        let _ = handles.playlists.set_text(format!("Playlists ({playlists})"));
    }
}

/// Tray switch, File > Minimize / Close window, theme and color mode check marks, metadata editing switch.
fn refresh_settings(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (background, theme, editing, mode, library_view, hidden_columns) = {
        let settings = lock(&state.settings);
        (settings.close_to_tray, settings.theme_name(), settings.metadata_editing, settings.mode().name(), settings.library_view(), settings.hidden_columns())
    };
    if let Some(handles) = handles(app) {
        for (name, column_item) in &handles.columns {
            let _ = column_item.set_checked(!hidden_columns.iter().any(|h| h == name));
        }
        for (name, view_item) in &handles.views {
            let _ = view_item.set_checked(*name == library_view);
        }
        for (name, mode_item) in &handles.modes {
            let _ = mode_item.set_checked(*name == mode);
        }
        let _ = handles.metadata_check.set_checked(editing);
        let items = handles.file.items().unwrap_or_default();
        let present = items.iter().any(|i| i.id() == EDIT_ID);
        if editing && !present {
            // right under "Show playlists file"
            if let Some(last) = items.iter().position(|i| i.id() == "file:playlists") {
                let _ = handles.file.insert(&handles.edit, last + 1);
            }
        } else if !editing && present {
            let _ = handles.file.remove(&handles.edit);
        }
        let _ = handles.background.set_checked(background);
        let _ = handles.minimize.set_enabled(background);
        let _ = handles.close.set_enabled(background);
        for (name, theme_item) in &handles.themes {
            let _ = theme_item.set_checked(*name == theme);
        }
    }
}

// ---------- Commands from the player window ----------

/// The selected song drives File > Edit metadata.
#[tauri::command]
pub fn set_selection(app: AppHandle, file: Option<String>) {
    let state = app.state::<AppState>();
    let selected = file.filter(|f| state.in_source(f)).map(Into::into);
    let enabled = selected.is_some();
    *lock(&state.selected) = selected;
    if let Some(handles) = handles(&app) {
        let _ = handles.edit.set_enabled(enabled);
    }
}

fn menu_text(text: &str) -> String {
    let short: String = if text.chars().count() > 45 { text.chars().take(44).chain("...".chars()).collect() } else { text.into() };
    short.replace('&', "&&") // '&' is a menu shortcut marker
}

/// Right click on a song row.
#[tauri::command]
pub fn show_row_menu(app: AppHandle, window: WebviewWindow, file: String) -> tauri::Result<()> {
    let state = app.state::<AppState>();
    if !state.in_source(&file) {
        return Ok(());
    }
    *lock(&state.row_menu_target) = Some(file.into());

    // accelerator = shown hint only (the keys are handled by the player window)
    let queue = item(&app, "row:queue", "Add to queue", Some("Q"))?;
    let mut playlist_menu = SubmenuBuilder::new(&app, "Add to playlist");
    let lists = lock(&state.playlists).list();
    for list in &lists {
        playlist_menu = playlist_menu.item(&item(&app, &format!("row:pl:{}", list.id), &menu_text(&list.name), None)?);
    }
    if !lists.is_empty() {
        playlist_menu = playlist_menu.separator();
    }
    let playlist_menu = playlist_menu.item(&item(&app, "row:newlist", "New playlist...", None)?).build()?;
    let mut menu = MenuBuilder::new(&app).item(&queue).item(&playlist_menu);
    if lock(&state.settings).metadata_editing {
        menu = menu.item(&item(&app, "row:edit", "Edit metadata", Some("CmdOrCtrl+E"))?);
    }
    let menu = menu.build()?;
    menu.popup(window.as_ref().window())
}

// ---------- What the items do ----------

#[derive(Serialize, Clone)]
struct ThemeChange {
    accent: &'static str,
    night: bool,
}

fn set_theme(app: &AppHandle, name: &str) {
    let state = app.state::<AppState>();
    lock(&state.settings).theme = name.into();
    state.save_settings();
    send_theme(app);
    refresh_settings(app);
}

pub fn send_theme(app: &AppHandle) {
    let state = app.state::<AppState>();
    let accent = lock(&state.settings).accent();
    let night = windows::is_night(app); // the dark interface is on right now (also with System default)
    let _ = app.emit("theme:changed", ThemeChange { accent, night });
    windows::apply_mode(app);
    app_icon::apply(app); // the tray and window icons follow the theme too
}

/// Preferences > Mode: dark (default), light, or the system's setting.
fn set_mode(app: &AppHandle, name: &str) {
    let Some((name, _)) = MODES.iter().find(|(n, _)| *n == name) else { return };
    let state = app.state::<AppState>();
    lock(&state.settings).mode = (*name).into();
    state.save_settings();
    send_theme(app);
    refresh_settings(app);
}

/// The menu text of a column of the song list.
fn column_label(name: &str) -> &'static str {
    match name {
        "artist" => "Artist",
        "album" => "Album",
        "genre" => "Genre",
        "track" => "Track",
        "duration" => "Time",
        _ => "Year",
    }
}

/// View > Show columns: shows or hides a column of the song list (saved in settings.json).
fn toggle_column(app: &AppHandle, name: &str) {
    let Some(name) = COLUMNS.iter().find(|c| **c == name) else { return };
    let state = app.state::<AppState>();
    let hidden = {
        let mut settings = lock(&state.settings);
        if let Some(at) = settings.hidden_columns.iter().position(|h| h == name) {
            settings.hidden_columns.remove(at);
        } else {
            settings.hidden_columns.push((*name).to_string());
        }
        settings.hidden_columns()
    };
    state.save_settings();
    windows::emit_player(app, "columns:hidden", hidden);
    refresh_settings(app);
}

/// Tells the player window what the main window shows (songs, albums or playlists).
fn send_library_view(app: &AppHandle) {
    let view = lock(&app.state::<AppState>().settings).library_view();
    windows::emit_player(app, "library:view", view);
}

/// The player window asks at start: what the main window shows.
#[tauri::command]
pub fn library_view(app: AppHandle) -> &'static str {
    lock(&app.state::<AppState>().settings).library_view()
}

/// View > Show library as: songs (the list), albums or playlists (covers to open).
fn set_library_view(app: &AppHandle, name: &str) {
    let Some((name, _)) = LIBRARY_VIEWS.iter().find(|(n, _)| *n == name) else { return };
    let state = app.state::<AppState>();
    lock(&state.settings).library_view = (*name).into();
    state.save_settings();
    send_library_view(app);
    refresh_settings(app);
}

/// File > Reload player: re-reads settings and playlists, then the library.
fn reload_player(app: &AppHandle) {
    let state = app.state::<AppState>();
    *lock(&state.settings) = crate::settings::Settings::load(&state.settings_path());
    lock(&state.playlists).load();
    lock(&state.track_cache).clear();
    tray::update(app);
    refresh_settings(app);
    send_theme(app);
    playlists::broadcast(app);
    send_library_view(app);
    windows::emit_player(app, "library:reload", ());
}

fn toggle_background(app: &AppHandle) {
    let state = app.state::<AppState>();
    {
        let mut settings = lock(&state.settings);
        settings.close_to_tray = !settings.close_to_tray;
    }
    state.save_settings();
    tray::update(app);
    refresh_settings(app);
}

fn editing_on(app: &AppHandle) -> bool {
    lock(&app.state::<AppState>().settings).metadata_editing
}

fn toggle_metadata_editing(app: &AppHandle) {
    let state = app.state::<AppState>();
    {
        let mut settings = lock(&state.settings);
        settings.metadata_editing = !settings.metadata_editing;
    }
    state.save_settings();
    refresh_settings(app);
}

fn reveal(app: &AppHandle, path: &Path) {
    let _ = app.opener().reveal_item_in_dir(path);
}

/// Help > Toggle developer tools: for the window the user is working in.
fn toggle_devtools(app: &AppHandle) {
    if let Some(win) = focused_window(app).or_else(|| windows::player(app)) {
        if win.is_devtools_open() {
            win.close_devtools();
        } else {
            win.open_devtools();
        }
    }
}

/// Every menu click (window menu, row menu, tray menu) arrives here. Windows are created off the main thread.
pub fn on_event(app: &AppHandle, id: &str) {
    if !fresh(id) {
        return;
    }
    let (app, id) = (app.clone(), id.to_string());
    tauri::async_runtime::spawn(async move { handle(&app, &id).await });
}

/// False when the same menu item was triggered a moment ago. The keys of the menu reach the app twice when both the
/// menu (native accelerator) and the web page (`menukeys.js`) see them: only the first one counts.
fn fresh(id: &str) -> bool {
    static LAST: std::sync::Mutex<Option<(String, std::time::Instant)>> = std::sync::Mutex::new(None);
    let mut last = lock(&LAST);
    let now = std::time::Instant::now();
    if let Some((previous, at)) = last.as_ref() {
        if previous == id && now.duration_since(*at) < std::time::Duration::from_millis(300) {
            return false;
        }
    }
    *last = Some((id.to_string(), now));
    true
}

/// The menu items that have a key. On some systems the web view keeps the keys for itself and the native menu never
/// sees them, so every window also sends them here (menukeys.js).
const SHORTCUT_IDS: [&str; 14] = [
    "file:source",
    "file:reload",
    EDIT_ID,
    "file:minimize",
    "file:close",
    "file:exit",
    "libview:songs",
    "libview:albums",
    "libview:playlists",
    "view:queue",
    "view:playlists",
    "help:shortcuts",
    "help:devtools",
    "win:close",
];

#[tauri::command]
pub fn menu_shortcut(app: AppHandle, id: String) {
    if !SHORTCUT_IDS.contains(&id.as_str()) {
        return;
    }
    // Minimize / Close window of the player only work in background mode (their menu items are disabled otherwise)
    if matches!(id.as_str(), "file:minimize" | "file:close") && !lock(&app.state::<AppState>().settings).close_to_tray {
        return;
    }
    on_event(&app, &id);
}

async fn handle(app: &AppHandle, id: &str) {
    let state = app.state::<AppState>();
    let selected = lock(&state.selected).clone();
    let row_target = lock(&state.row_menu_target).clone().map(|p| p.to_string_lossy().into_owned());

    match id {
        EDIT_ID => {
            if let (Some(file), true) = (selected, editing_on(app)) {
                editor::open_window(app, &file.to_string_lossy());
            }
        }
        "pref:metadata" => toggle_metadata_editing(app),
        "file:source" => library::change_source(app.clone()).await,
        "file:reload" => reload_player(app),
        "file:settings" => reveal(app, &state.settings_path()),
        "file:playlists" => {
            if !state.playlists_path().exists() {
                lock(&state.playlists).save();
            }
            reveal(app, &state.playlists_path());
        }
        "file:exit" | tray::EXIT_ID => windows::quit(app),
        "view:queue" => queue::open_window(app),
        "view:playlists" => playlists::open_window(app),
        "view:background" => toggle_background(app),
        "file:minimize" => {
            if let Some(win) = windows::player(app) {
                let _ = win.minimize();
            }
        }
        "file:close" => {
            if let Some(win) = windows::player(app) {
                let _ = win.close();
            }
        }
        "help:devtools" => toggle_devtools(app),
        "help:shortcuts" => shortcuts::open_window(app),
        "help:about" => update::show_about(app),
        "help:update" => update::start_check(app),
        "win:close" => {
            if let Some(win) = focused_window(app) {
                let _ = win.close();
            }
        }
        tray::SHOW_ID => windows::show_player(app),
        "row:queue" => {
            if let Some(path) = row_target {
                windows::emit_player(app, "queue:add", serde_json::json!({ "path": path }));
            }
        }
        "row:edit" => {
            if let (Some(path), true) = (row_target, editing_on(app)) {
                editor::open_window(app, &path);
            }
        }
        "row:newlist" => {
            if let (Some(path), Some(player)) = (row_target, windows::player(app)) {
                playlists::create_with_prompt(app, &player, vec![path], "").await;
            }
        }
        other => {
            if let (Some(list_id), Some(path)) = (other.strip_prefix("row:pl:"), row_target) {
                playlists::add_songs(app, list_id, vec![path]);
            } else if let Some(name) = other.strip_prefix("theme:") {
                set_theme(app, name);
            } else if let Some(name) = other.strip_prefix("mode:") {
                set_mode(app, name);
            } else if let Some(name) = other.strip_prefix("libview:") {
                set_library_view(app, name);
            } else if let Some(name) = other.strip_prefix("col:") {
                toggle_column(app, name);
            }
        }
    }
}

