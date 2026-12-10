use crate::default_player;
use crate::folder;
use crate::glass::{self, GlassRect};
use crate::haptics::{self, Haptic};
use crate::open_panel;
use crate::player::{Player, PlayerSnapshot, Thumbnailer, TrackKind};
use crate::settings::{Settings, SettingsStore};
use crate::timing::{StartupTimings, TimingRecorder};
use crate::video;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State, WebviewWindow};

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
pub fn haptic(kind: Haptic) {
    haptics::perform(kind);
}

#[tauri::command]
pub fn player_set_speed(speed: f64, state: State<'_, AppState>) -> Result<(), String> {
    state.player.set_speed(speed)
}

/// Sets A, then B, then clears the loop.
#[tauri::command]
pub fn player_ab_loop(state: State<'_, AppState>) -> Result<(), String> {
    state.player.command(&["ab-loop"])
}

/// Repeats the whole video, or stops to; returns which.
#[tauri::command(async)]
pub fn player_toggle_repeat(state: State<'_, AppState>) -> Result<bool, String> {
    let next = state.player.get_string("loop-file").as_deref() == Some("no");
    state
        .player
        .set_string("loop-file", if next { "inf" } else { "no" })?;
    Ok(next)
}

#[tauri::command]
pub fn player_step_frame(back: bool, state: State<'_, AppState>) -> Result<(), String> {
    let command = if back {
        "frame-back-step"
    } else {
        "frame-step"
    };
    state.player.command(&[command])
}

#[tauri::command]
pub fn player_step_chapter(step: i32, state: State<'_, AppState>) -> Result<(), String> {
    state.player.command(&["add", "chapter", &step.to_string()])
}

/// Opens the next or previous video in the folder. Returns `false` at its end.
#[tauri::command(async)]
pub fn player_step_file(step: isize, state: State<'_, AppState>) -> Result<bool, String> {
    let path = state.player.snapshot().path.ok_or("No video is open")?;
    match folder::neighbour(std::path::Path::new(&path), step)? {
        Some(next) => state.player.load_file(&next).map(|()| true),
        None => Ok(false),
    }
}

/// Saves the current frame in Pictures/VidP and returns the file's name.
#[tauri::command(async)]
pub fn player_screenshot(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let dir = app
        .path()
        .picture_dir()
        .map_err(|e| e.to_string())?
        .join("VidP");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let snap = state.player.snapshot();
    let video = snap.filename.unwrap_or_default();
    let stem = std::path::Path::new(&video)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    // Milliseconds, so stepping through frames gives each its own file.
    let time = (snap.time_pos.max(0.0) * 1000.0) as u64;
    let name = format!("{stem} {}.{:03}s.png", time / 1000, time % 1000);
    let path = dir.join(&name);
    if !path.exists() {
        state
            .player
            .command_sync(&["screenshot-to-file", &path.to_string_lossy(), "subtitles"])?;
    }
    Ok(name)
}

/// A small preview of the open video; see `Thumbnailer::frame` for the bytes.
#[tauri::command(async)]
pub fn thumbnail(
    seconds: f64,
    state: State<'_, AppState>,
    thumbnails: State<'_, Thumbnailer>,
) -> Result<tauri::ipc::Response, String> {
    let snap = state.player.snapshot();
    let path = snap.path.ok_or("No video is open")?;
    let aspect = snap.video_width as f64 / snap.video_height as f64;
    thumbnails
        .frame(&path, aspect, seconds)
        .map(tauri::ipc::Response::new)
}

#[tauri::command(async)]
pub fn thumbnails_close(thumbnails: State<'_, Thumbnailer>) {
    thumbnails.close();
}

#[tauri::command]
pub fn toggle_mini_player(window: WebviewWindow) -> Result<bool, String> {
    video::toggle_mini_player(&window)
}

#[tauri::command]
pub fn toggle_float(window: WebviewWindow) -> Result<bool, String> {
    let next = !window.is_always_on_top().map_err(|e| e.to_string())?;
    window.set_always_on_top(next).map_err(|e| e.to_string())?;
    Ok(next)
}

#[tauri::command]
pub fn ui_ready(app: AppHandle, state: State<'_, AppState>) -> StartupTimings {
    if state.timing.mark_ui_ready() {
        app.exit(0);
    }
    state.timing.snapshot()
}
