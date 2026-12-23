//! While a song plays the computer stays awake and the screen stays on, like a video player.
//! The player window reports play/pause; nothing is blocked while paused or stopped.

use crate::state::{lock, AppState};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager};

#[tauri::command]
pub fn set_playing(app: AppHandle, playing: bool) {
    let state = app.state::<AppState>();
    state.playing.store(playing, Ordering::SeqCst);
    let mut awake = lock(&state.awake);
    if playing && awake.is_none() {
        *awake = keepawake::Builder::default()
            .display(true)
            .idle(true)
            .reason("Playing music")
            .app_name("Kyoku")
            .app_reverse_domain("local.kyoku.player")
            .create()
            .ok();
    } else if !playing {
        *awake = None; // dropping the guard releases it
    }
}
