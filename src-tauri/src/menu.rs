//! The menu bar (player window only), the row context menu, and what each menu item does.
//! Items whose text or state changes are kept in `MenuHandles` and updated in place; the menu is built once.
//! Menu item ids are "area:action"; the row menu uses "row:..." and the tray menu "tray:...".

use crate::{
    app_icon, editor, library, playlists, queue,
    settings::THEMES,
    state::{lock, AppState},
    tray, windows,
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
    technical: Submenu<Wry>,
    metadata_check: CheckMenuItem<Wry>,
    queue: Item,
    playlists: Item,
    background: Item,
    minimize: Item,
    close: Item,
    themes: Vec<(&'static str, CheckMenuItem<Wry>)>,
}

fn item(app: &AppHandle, id: &str, text: &str, accelerator: Option<&str>) -> tauri::Result<Item> {
    let mut builder = MenuItemBuilder::with_id(id, text);
    if let Some(keys) = accelerator {
        builder = builder.accelerator(keys);
    }
    builder.build(app)
}

const EDIT_ID: &str = "tech:edit";

fn background_text(on: bool) -> String {
    // A plain item showing the state: a checkbox would add a check column to every item of the menu
    format!("Keep running in background (tray): {}", if on { "On" } else { "Off" })
}

/// Builds the menu bar and remembers the items that change later.
pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let state = app.state::<AppState>();
    let (background, theme, editing) = {
        let settings = lock(&state.settings);
        (settings.close_to_tray, settings.theme_name(), settings.metadata_editing)
    };

    // Technical > Edit metadata: only in the menu while metadata editing is switched on, enabled only while a row is selected
    let edit = item(app, EDIT_ID, "Edit metadata", Some("CmdOrCtrl+E"))?;
    edit.set_enabled(lock(&state.selected).is_some())?;
    let metadata_check = CheckMenuItem::with_id(app, "tech:metadata", "Enable metadata editing", true, editing, None::<&str>)?;
    let queue = item(app, "view:queue", &format!("Queue ({})", lock(&state.queue).len()), Some("CmdOrCtrl+Shift+Q"))?;
    let playlists = item(app, "view:playlists", &format!("Playlists ({})", lock(&state.playlists).len()), Some("CmdOrCtrl+Shift+P"))?;
    let background_item = item(app, "view:background", &background_text(background), None)?;
    // Plain items (role items ignore `enabled`), only active in background mode
    let minimize = item(app, "view:minimize", "Minimize window", Some("CmdOrCtrl+M"))?;
    let close = item(app, "view:close", "Close window", Some("CmdOrCtrl+W"))?;
    minimize.set_enabled(background)?;
    close.set_enabled(background)?;

    let themes: Vec<(&'static str, CheckMenuItem<Wry>)> = THEMES
        .iter()
        .map(|(name, _)| {
            let label = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
            CheckMenuItem::with_id(app, format!("theme:{name}"), label, true, *name == theme, None::<&str>).map(|i| (*name, i))
        })
        .collect::<tauri::Result<_>>()?;
    let mut theme_menu = SubmenuBuilder::new(app, "Choose a theme");
    for (_, theme_item) in &themes {
        theme_menu = theme_menu.item(theme_item);
    }
    let theme_menu = theme_menu.build()?;

    let file = SubmenuBuilder::new(app, "File")
        .item(&item(app, "file:source", "Change source", Some("CmdOrCtrl+O"))?)
        .item(&item(app, "file:reload", "Reload player", Some("CmdOrCtrl+R"))?)
        .separator()
        .item(&item(app, "file:exit", "Exit", Some("CmdOrCtrl+Q"))?)
        .build()?;
    let view = SubmenuBuilder::new(app, "View")
        .item(&queue)
        .item(&playlists)
        .item(&item(app, "view:search", "Advanced search", Some("CmdOrCtrl+Shift+F"))?)
        .separator()
        .item(&background_item)
        .item(&minimize)
        .item(&close)
        .separator()
        .item(&theme_menu)
        .build()?;
    let mut technical = SubmenuBuilder::new(app, "Technical")
        .item(&item(app, "tech:settings", "Show settings file", None)?)
        .item(&item(app, "tech:playlists", "Show playlists file", None)?)
        .item(&item(app, "tech:devtools", "Toggle developer tools", None)?)
        .separator()
        .item(&metadata_check);
    if editing {
        technical = technical.item(&edit);
    }
    let technical = technical.build()?;

    *lock(&state.menu) = Some(MenuHandles { edit, technical: technical.clone(), metadata_check, queue, playlists, background: background_item, minimize, close, themes });
    MenuBuilder::new(app).item(&file).item(&view).item(&technical).build()
}

// ---------- No empty column at the left of the menu items (Windows) ----------
// Windows reserves a column for check marks and icons in every menu. A menu without any check item does not need it:
// MNS_NOCHECK removes it. Menus that do have check items (Technical, the theme list) are left alone. Best effort: a failure
// only leaves the column in place.

#[cfg(windows)]
mod gutter {
    use std::ffi::c_void;

    #[repr(C)]
    struct MenuInfo {
        size: u32,
        mask: u32,
        style: u32,
        max_height: u32,
        background: *mut c_void,
        help_id: u32,
        data: usize,
    }

    const MIM_STYLE: u32 = 0x0000_0010;
    const MNS_NOCHECK: u32 = 0x8000_0000;

    #[link(name = "user32")]
    extern "system" {
        fn GetMenu(window: isize) -> isize;
        fn GetSubMenu(menu: isize, position: i32) -> isize;
        fn SetMenuInfo(menu: isize, info: *const MenuInfo) -> i32;
    }

    /// `menu` is a native menu handle (HMENU).
    pub fn remove(menu: isize) {
        if menu == 0 {
            return;
        }
        let info = MenuInfo { size: std::mem::size_of::<MenuInfo>() as u32, mask: MIM_STYLE, style: MNS_NOCHECK, max_height: 0, background: std::ptr::null_mut(), help_id: 0, data: 0 };
        // SAFETY: `menu` comes from the window's own menu bar / from tauri's menu objects and `info` is a valid MENUINFO.
        unsafe { SetMenuInfo(menu, &info) };
    }

    /// The first `count` drop-downs of the window's menu bar (File and View: no check items of their own;
    /// Technical has one, so it keeps its column).
    pub fn remove_in_menu_bar(window: isize, count: i32) {
        // SAFETY: plain Win32 queries on the window handle of an existing window.
        unsafe {
            let bar = GetMenu(window);
            if bar == 0 {
                return;
            }
            for position in 0..count {
                let drop_down = GetSubMenu(bar, position);
                if drop_down == 0 {
                    break;
                }
                remove(drop_down);
            }
        }
    }
}

/// Call once after the window with the menu bar exists.
pub fn remove_check_gutter(window: &WebviewWindow) {
    #[cfg(windows)]
    {
        if let Ok(hwnd) = window.hwnd() {
            gutter::remove_in_menu_bar(hwnd.0 as isize, 2); // File, View
        }
    }
    #[cfg(not(windows))]
    let _ = window;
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

/// Background mode item, Minimize / Close window, theme check marks, metadata editing switch.
fn refresh_settings(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (background, theme, editing) = {
        let settings = lock(&state.settings);
        (settings.close_to_tray, settings.theme_name(), settings.metadata_editing)
    };
    if let Some(handles) = handles(app) {
        let _ = handles.metadata_check.set_checked(editing);
        let present = handles.technical.items().map_or(false, |items| items.iter().any(|i| i.id() == EDIT_ID));
        if editing && !present {
            let _ = handles.technical.append(&handles.edit);
        } else if !editing && present {
            let _ = handles.technical.remove(&handles.edit);
        }
        let _ = handles.background.set_text(background_text(background));
        let _ = handles.minimize.set_enabled(background);
        let _ = handles.close.set_enabled(background);
        for (name, theme_item) in &handles.themes {
            let _ = theme_item.set_checked(*name == theme);
        }
    }
}

// ---------- Commands from the player window ----------

/// The selected song drives Technical > Edit metadata.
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
    #[cfg(windows)]
    {
        if let Ok(handle) = menu.hpopupmenu() {
            gutter::remove(handle);
        }
        if let Ok(handle) = playlist_menu.hpopupmenu() {
            gutter::remove(handle);
        }
    }
    menu.popup(window.as_ref().window())
}

// ---------- What the items do ----------

#[derive(Serialize, Clone)]
struct Accent {
    accent: &'static str,
}

fn set_theme(app: &AppHandle, name: &str) {
    let state = app.state::<AppState>();
    lock(&state.settings).theme = name.into();
    state.save_settings();
    send_theme(app);
    refresh_settings(app);
}

fn send_theme(app: &AppHandle) {
    let accent = lock(&app.state::<AppState>().settings).accent();
    let _ = app.emit("theme:changed", Accent { accent });
    app_icon::apply(app); // the tray and window icons follow the theme too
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

fn toggle_devtools(app: &AppHandle) {
    if let Some(win) = windows::player(app) {
        if win.is_devtools_open() {
            win.close_devtools();
        } else {
            win.open_devtools();
        }
    }
}

/// Every menu click (window menu, row menu, tray menu) arrives here. Windows are created off the main thread.
pub fn on_event(app: &AppHandle, id: &str) {
    let (app, id) = (app.clone(), id.to_string());
    tauri::async_runtime::spawn(async move { handle(&app, &id).await });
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
        "tech:metadata" => toggle_metadata_editing(app),
        "file:source" => library::change_source(app.clone()).await,
        "file:reload" => reload_player(app),
        "tech:settings" => reveal(app, &state.settings_path()),
        "tech:playlists" => {
            if !state.playlists_path().exists() {
                lock(&state.playlists).save();
            }
            reveal(app, &state.playlists_path());
        }
        "file:exit" | tray::EXIT_ID => windows::quit(app),
        "view:queue" => queue::open_window(app),
        "view:playlists" => playlists::open_window(app),
        "view:search" => windows::emit_player(app, "search:advanced", ()),
        "view:background" => toggle_background(app),
        "view:minimize" => {
            if let Some(win) = windows::player(app) {
                let _ = win.minimize();
            }
        }
        "view:close" => {
            if let Some(win) = windows::player(app) {
                let _ = win.close();
            }
        }
        "tech:devtools" => toggle_devtools(app),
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
            }
        }
    }
}

