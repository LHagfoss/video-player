#[cfg(target_os = "macos")]
mod macos;

use crate::player::Player;
use crate::timing::TimingRecorder;
use std::sync::Arc;
use tauri::{AppHandle, WebviewWindow};

pub fn attach_video_surface(
    window: &WebviewWindow,
    player: Arc<Player>,
    timing: Arc<TimingRecorder>,
    app: AppHandle,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        macos::attach_video_surface(window, player, timing, app)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, player, timing, app);
        Err("video surface not implemented on this platform yet".into())
    }
}

pub fn set_chrome_visible(window: &WebviewWindow, visible: bool) {
    #[cfg(target_os = "macos")]
    {
        macos::set_chrome_visible(window, visible);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, visible);
    }
}

pub fn set_cursor_visible(window: &WebviewWindow, visible: bool) {
    #[cfg(target_os = "macos")]
    {
        macos::set_cursor_visible(window, visible);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, visible);
    }
}
