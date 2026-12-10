#[cfg(target_os = "macos")]
mod frame_timing;
#[cfg(target_os = "macos")]
mod gpu;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
mod pinch;
#[cfg(target_os = "macos")]
mod window_buttons;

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

/// Pinching the trackpad enters and leaves fullscreen.
pub fn install_pinch(window: &WebviewWindow, player: Arc<Player>) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        pinch::install(window, player)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, player);
        Ok(())
    }
}

pub fn request_redraw(window: &WebviewWindow) {
    #[cfg(target_os = "macos")]
    {
        macos::request_redraw(window);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = window;
    }
}

pub fn set_chrome_visible(window: &WebviewWindow, visible: bool) {
    #[cfg(target_os = "macos")]
    {
        window_buttons::set_visible(window, visible);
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

pub fn set_window_aspect_ratio(window: &WebviewWindow, width: f64, height: f64, resize: bool) {
    #[cfg(target_os = "macos")]
    {
        macos::set_window_aspect_ratio(window, width, height, resize);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, width, height, resize);
    }
}

/// The GPU's name, when the platform tells us.
pub fn gpu_name() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        gpu::name()
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}
