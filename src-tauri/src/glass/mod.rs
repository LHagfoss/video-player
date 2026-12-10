#[cfg(target_os = "macos")]
mod macos;

use serde::Deserialize;
use tauri::WebviewWindow;

#[derive(Debug, Clone, Deserialize)]
pub struct GlassRect {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub radius: f64,
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub viewport_w: f64,
    #[serde(default)]
    pub viewport_h: f64,
}

fn default_opacity() -> f64 {
    1.0
}

pub fn init_glass_layer(window: &WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        macos::init_glass_layer(window)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = window;
        Ok(())
    }
}

pub fn set_glass_rects(window: &WebviewWindow, rects: Vec<GlassRect>) {
    #[cfg(target_os = "macos")]
    {
        macos::set_glass_rects(window, rects);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, rects);
    }
}
