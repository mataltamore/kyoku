//! Help > About Kyoku (a small window) and Help > Check for updates.
//!
//! The check only happens when the user asks for it. Kyoku never contacts GitHub on its own.
//! The player page does the request (api.github.com is the only outside address its security policy allows, see
//! tauri.conf.json) and reports the tag of the latest release; the comparison and the messages are done here.
//! Nothing is downloaded or installed: a newer version opens its release page in the browser.

use crate::{menu, windows};
use tauri::{AppHandle, Wry};
use tauri_plugin_dialog::{DialogExt, MessageDialogBuilder, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;

/// The GitHub repository that holds the releases (replace `<dev_user>` with the GitHub user name).
const REPO: &str = "mataltamore/kyoku";

fn current_version(app: &AppHandle) -> String {
    app.package_info().version.to_string()
}

/// The project page: what the About window shows and opens.
fn repo_url() -> String {
    format!("https://github.com/{REPO}")
}

fn releases_url() -> String {
    format!("https://github.com/{REPO}/releases")
}

/// The page of one release. A tag with unexpected characters falls back to the latest release.
fn release_url(tag: &str) -> String {
    let plain = !tag.is_empty() && tag.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    if plain {
        format!("{}/tag/{tag}", releases_url())
    } else {
        format!("{}/latest", releases_url())
    }
}

/// "v1.2.3" -> [1, 2, 3]. Missing parts count as 0 and a suffix like "-beta" is ignored. None when there is no number.
fn parse_version(text: &str) -> Option<Vec<u64>> {
    let text = text.trim().trim_start_matches(['v', 'V']);
    let parts: Vec<u64> = text
        .split('.')
        .map_while(|part| {
            let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        })
        .collect();
    (!parts.is_empty()).then_some(parts)
}

/// Is `latest` a higher version than `current`? None when one of them cannot be read.
fn is_newer(latest: &str, current: &str) -> Option<bool> {
    let (mut latest, mut current) = (parse_version(latest)?, parse_version(current)?);
    let len = latest.len().max(current.len());
    latest.resize(len, 0);
    current.resize(len, 0);
    Some(latest > current)
}

/// A message box over the player window.
fn message_box(app: &AppHandle, title: &str, text: String, kind: MessageDialogKind) -> MessageDialogBuilder<Wry> {
    let dialog = app.dialog().message(text).title(title).kind(kind);
    match windows::player(app) {
        Some(player) => dialog.parent(&player),
        None => dialog,
    }
}

/// Help > About Kyoku: a small window (a message box cannot hold a link that can be opened or copied).
pub fn show_about(app: &AppHandle) {
    if windows::reveal_existing(app, "about") {
        return;
    }
    let Some(player) = windows::player(app) else { return };
    let built = windows::builder(app, "about", "about.html", "About Kyoku", 440.0, 210.0)
        .parent(&player)
        .and_then(|b| Ok(b.resizable(false).minimizable(false).maximizable(false).menu(menu::helper_window_menu(app)?).build()?));
    if let Ok(win) = built {
        windows::return_focus_on_close(app, &win);
        windows::center_over(&player, &win);
        let _ = win.show();
    }
}

#[derive(serde::Serialize)]
pub struct AboutInfo {
    version: String,
    url: String,
}

#[tauri::command]
pub fn about_info(app: AppHandle) -> AboutInfo {
    AboutInfo { version: current_version(&app), url: repo_url() }
}

/// The About window's "Open link" button (the page cannot open addresses itself).
#[tauri::command]
pub fn about_open(app: AppHandle) {
    let _ = app.opener().open_url(repo_url(), None::<&str>);
}

/// Help > Check for updates: asks the player page to look up the latest release (answer: `update_report`).
pub fn start_check(app: &AppHandle) {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    windows::emit_player(app, "update:check", serde_json::json!({ "url": url }));
}

/// The player page reports what GitHub answered: the tag of the latest release, or what went wrong.
#[tauri::command]
pub async fn update_report(app: AppHandle, tag: Option<String>, error: Option<String>) {
    const TITLE: &str = "Check for updates";
    let current = current_version(&app);

    let Some(tag) = tag.filter(|t| !t.is_empty()) else {
        let reason = error.unwrap_or_else(|| "No answer from GitHub.".into());
        let text = format!("Kyoku could not check for updates.\n{reason}\n\nYou can look for new versions at\n{}", releases_url());
        message_box(&app, TITLE, text, MessageDialogKind::Error).show(|_| {});
        return;
    };

    match is_newer(&tag, &current) {
        Some(true) => {
            let text = format!("A new version of Kyoku is available: {tag}\nYou are using {current}.");
            let url = release_url(&tag);
            let opener = app.clone();
            message_box(&app, TITLE, text, MessageDialogKind::Info)
                .buttons(MessageDialogButtons::OkCancelCustom("Open download page".into(), "Later".into()))
                .show(move |open| {
                    if open {
                        let _ = opener.opener().open_url(url, None::<&str>);
                    }
                });
        }
        Some(false) => {
            message_box(&app, TITLE, format!("Kyoku is up to date.\nVersion {current}"), MessageDialogKind::Info).show(|_| {});
        }
        None => {
            let text = format!("The latest release is called \"{tag}\", which Kyoku cannot compare with version {current}.\n\nSee {}", releases_url());
            message_box(&app, TITLE, text, MessageDialogKind::Warning).show(|_| {});
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_by_number_not_by_text() {
        assert_eq!(is_newer("v1.1.1", "1.1.0"), Some(true));
        assert_eq!(is_newer("v1.10.0", "1.9.0"), Some(true)); // 10 > 9
        assert_eq!(is_newer("2.0", "1.9.9"), Some(true));
        assert_eq!(is_newer("v1.1.0", "1.1.0"), Some(false));
        assert_eq!(is_newer("1.1", "1.1.0"), Some(false)); // missing parts are 0
        assert_eq!(is_newer("v1.0.0", "1.1.0"), Some(false));
        assert_eq!(is_newer("V1.2.0-beta", "1.1.0"), Some(true));
    }

    #[test]
    fn unreadable_versions_give_no_answer() {
        assert_eq!(is_newer("latest", "1.1.0"), None);
        assert_eq!(is_newer("", "1.1.0"), None);
        assert_eq!(is_newer("v1.2.0", "unknown"), None);
    }

    #[test]
    fn release_links_only_contain_safe_tags() {
        assert_eq!(release_url("v1.2.0"), format!("https://github.com/{REPO}/releases/tag/v1.2.0"));
        assert_eq!(release_url("v1/../x"), format!("https://github.com/{REPO}/releases/latest"));
        assert_eq!(release_url("a b"), format!("https://github.com/{REPO}/releases/latest"));
        assert_eq!(release_url(""), format!("https://github.com/{REPO}/releases/latest"));
    }
}
