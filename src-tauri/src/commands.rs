use crate::glass::{self, GlassRect};
use crate::player::{Player, PlayerSnapshot};
use crate::timing::{StartupTimings, TimingRecorder};
use crate::video;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, State, WebviewWindow};

pub struct AppState {
    pub player: Arc<Player>,
    pub timing: Arc<TimingRecorder>,
}

#[tauri::command]
pub fn player_snapshot(state: State<'_, AppState>) -> PlayerSnapshot {
    state.player.snapshot()
}

#[tauri::command]
pub fn player_load(path: String, state: State<'_, AppState>) -> Result<(), String> {
    let pb = PathBuf::from(path);
    if !pb.exists() {
        return Err(format!("file not found: {}", pb.display()));
    }
    state.player.load_file(&pb)
}

#[tauri::command]
pub fn player_toggle_pause(state: State<'_, AppState>) -> Result<bool, String> {
    state.player.toggle_pause()
}

#[tauri::command]
pub fn player_set_pause(paused: bool, state: State<'_, AppState>) -> Result<(), String> {
    state.player.set_pause(paused)
}

#[tauri::command]
pub fn player_seek_relative(seconds: f64, state: State<'_, AppState>) -> Result<(), String> {
    state.player.seek_relative(seconds)
}

#[tauri::command]
pub fn player_seek_absolute(seconds: f64, state: State<'_, AppState>) -> Result<(), String> {
    state.player.seek_absolute(seconds)
}

#[tauri::command]
pub fn player_set_volume(volume: f64, state: State<'_, AppState>) -> Result<(), String> {
    state.player.set_volume(volume)
}

#[tauri::command]
pub fn player_set_mute(muted: bool, state: State<'_, AppState>) -> Result<(), String> {
    state.player.set_mute(muted)
}

#[tauri::command]
pub fn player_toggle_mute(state: State<'_, AppState>) -> Result<bool, String> {
    state.player.toggle_mute()
}

#[tauri::command]
pub fn set_glass_rects(window: WebviewWindow, rects: Vec<GlassRect>) {
    glass::set_glass_rects(&window, rects);
}

#[tauri::command]
pub fn set_chrome_visible(window: WebviewWindow, visible: bool) {
    video::set_chrome_visible(&window, visible);
}

#[tauri::command]
pub fn set_cursor_visible(window: WebviewWindow, visible: bool) {
    video::set_cursor_visible(&window, visible);
}

#[tauri::command]
pub fn toggle_fullscreen(window: WebviewWindow) -> Result<bool, String> {
    let is_fs = window.is_fullscreen().map_err(|e| e.to_string())?;
    let next = !is_fs;
    window.set_fullscreen(next).map_err(|e| e.to_string())?;
    Ok(next)
}

#[tauri::command]
pub fn start_dragging(window: WebviewWindow) -> Result<(), String> {
    window.start_dragging().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn ui_ready(app: AppHandle, state: State<'_, AppState>) -> StartupTimings {
    if state.timing.mark_ui_ready() {
        app.exit(0);
    }
    state.timing.snapshot()
}
