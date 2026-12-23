//! The app icon follows the theme: a vinyl record whose label has the accent color.
//! One set of images per theme (icons/themes/<name>/, made by `npm run icons`) is built into the program.
//! The tray icon and the icon of every window (title bar, Alt+Tab) change when the theme changes.
//! The .exe, the installer and the taskbar button use the default theme's icon: Windows reads those from the file.

use crate::{
    settings::DEFAULT_THEME,
    state::{lock, AppState},
    tray,
};
use tauri::{image::Image, AppHandle, Manager};

/// Name, 256 px image (windows), 64 px image (tray) for each theme.
macro_rules! theme_icons {
    ($($name:literal),+) => {
        [$((
            $name,
            include_bytes!(concat!("../icons/themes/", $name, "/256x256.png")) as &[u8],
            include_bytes!(concat!("../icons/themes/", $name, "/64x64.png")) as &[u8],
        )),+]
    };
}

/// Same names as `THEMES` in settings.rs (a test checks it). Add a theme there, here, then run `npm run icons`.
static ICONS: [(&str, &[u8], &[u8]); 6] = theme_icons!("blue", "purple", "red", "yellow", "orange", "green");

fn entry(theme: &str) -> &'static (&'static str, &'static [u8], &'static [u8]) {
    let find = |name: &str| ICONS.iter().find(|(n, ..)| *n == name);
    find(theme).or_else(|| find(DEFAULT_THEME)).unwrap_or(&ICONS[0])
}

/// The icon of the windows for this theme.
pub fn window_icon(theme: &str) -> Option<Image<'static>> {
    Image::from_bytes(entry(theme).1).ok()
}

/// The icon of the tray for this theme.
pub fn tray_icon(theme: &str) -> Option<Image<'static>> {
    Image::from_bytes(entry(theme).2).ok()
}

/// Gives the tray icon and every open window the icon of the selected theme.
pub fn apply(app: &AppHandle) {
    let theme = lock(&app.state::<AppState>().settings).theme_name();
    if let Some(tray) = app.tray_by_id(tray::ID) {
        let _ = tray.set_icon(tray_icon(theme));
    }
    if let Some(icon) = window_icon(theme) {
        for window in app.webview_windows().values() {
            let _ = window.set_icon(icon.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::THEMES;

    #[test]
    fn every_theme_has_an_icon_and_the_images_load() {
        assert_eq!(ICONS.len(), THEMES.len());
        for (name, _) in THEMES {
            assert!(ICONS.iter().any(|(n, ..)| *n == name), "no icon for theme {name}");
            assert!(window_icon(name).is_some_and(|i| (i.width(), i.height()) == (256, 256)), "bad window icon for {name}");
            assert!(tray_icon(name).is_some_and(|i| (i.width(), i.height()) == (64, 64)), "bad tray icon for {name}");
        }
    }

    #[test]
    fn an_unknown_theme_gets_the_default_icon() {
        assert_eq!(entry("pink").0, DEFAULT_THEME);
    }
}
