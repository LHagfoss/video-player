use crate::default_player;
use crate::glass::{self, GlassRect};
use crate::open_panel;
use crate::player::{Player, PlayerSnapshot, TrackKind};
use crate::settings::{Settings, SettingsStore};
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

/// Event carrying `true` while a file is dragged over the window.
pub const DRAG_EVENT_NAME: &str = "ui:drag";

/// Shows the native Open panel and loads the pick. Returns `false` on cancel.
/// Async so the panel's modal loop never blocks the IPC thread it answers on.
#[tauri::command]
pub async fn open_video_dialog(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let player = std::sync::Arc::clone(&state.player);
    tauri::async_runtime::spawn_blocking(move || open_panel::open_and_load(&window, &player))
        .await
        .map_err(|e| e.to_string())?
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
pub fn set_aspect_ratio(
    window: WebviewWindow,
    state: State<'_, AppState>,
    ratio: String,
) -> Result<(), String> {
    match ratio.as_str() {
        "free" => {
            state.player.set_video_aspect("-1")?;
            video::set_window_aspect_ratio(&window, 0.0, 0.0, false);
            Ok(())
        }
        "auto" => {
            state.player.set_video_aspect("-1")?;
            let snap = state.player.snapshot();
            if snap.video_width > 0 && snap.video_height > 0 {
                video::set_window_aspect_ratio(
                    &window,
                    snap.video_width as f64,
                    snap.video_height as f64,
                    true,
                );
            }
            Ok(())
        }
        custom => {
            let (w, h) = parse_aspect_ratio(custom)
                .ok_or_else(|| format!("invalid aspect ratio: {custom}"))?;
            state.player.set_video_aspect(custom)?;
            video::set_window_aspect_ratio(&window, w, h, true);
            Ok(())
        }
    }
}

fn parse_aspect_ratio(s: &str) -> Option<(f64, f64)> {
    let (a, b) = s.split_once(':')?;
    let w: f64 = a.trim().parse().ok()?;
    let h: f64 = b.trim().parse().ok()?;
    if w > 0.0 && h > 0.0 {
        Some((w, h))
    } else {
        None
    }
}

/// Event that opens the settings panel (app menu > Settings…, Cmd+,).
pub const SETTINGS_EVENT_NAME: &str = "ui:settings";

#[tauri::command]
pub fn settings_get(store: State<'_, SettingsStore>) -> Settings {
    store.get()
}

/// Applies and saves. Returns the values after clamping.
#[tauri::command]
pub fn settings_set(
    settings: Settings,
    store: State<'_, SettingsStore>,
    state: State<'_, AppState>,
) -> Result<Settings, String> {
    let result = store.set(settings);
    state.player.set_sub_scale(store.get().sub_scale)?;
    result
}

#[tauri::command]
pub fn player_set_sub_delay(seconds: f64, state: State<'_, AppState>) -> Result<(), String> {
    state.player.set_sub_delay(seconds)
}

/// Picks an audio or subtitle track; no `id` turns that kind off.
#[tauri::command(async)]
pub fn player_set_track(
    kind: TrackKind,
    id: Option<i64>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.player.set_track(kind, id)
}

#[tauri::command]
pub fn is_default_player(app: AppHandle) -> bool {
    default_player::is_default(&app.config().identifier)
}

#[tauri::command]
pub fn make_default_player(app: AppHandle) -> Result<(), String> {
    default_player::make_default(&app.config().identifier)
}

#[tauri::command]
pub fn ui_ready(app: AppHandle, state: State<'_, AppState>) -> StartupTimings {
    if state.timing.mark_ui_ready() {
        app.exit(0);
    }
    state.timing.snapshot()
}
