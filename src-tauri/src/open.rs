//! Opening files, whichever way they come in: a drop, Finder or the CLI.

use crate::commands::AppState;
use crate::player::is_subtitle_file;
use crate::video;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

/// A short message for the user, shown as a HUD pill.
pub const NOTICE_EVENT_NAME: &str = "ui:notice";

/// Mirrored in `src/ipc/player.ts`.
#[derive(Clone, Serialize)]
struct Notice {
    title: &'static str,
    detail: String,
}

/// Plays the first video. Subtitle files go with it, or onto the video that is
/// already open.
pub fn open_paths(app: &AppHandle, paths: Vec<PathBuf>) -> Result<(), String> {
    let state = app
        .try_state::<AppState>()
        .ok_or("VidP is still starting")?;
    let player = Arc::clone(&state.player);
    let (subtitles, videos): (Vec<_>, Vec<_>) =
        paths.into_iter().partition(|p| is_subtitle_file(p));

    if let Some(video) = videos.first() {
        return player.load_with_subtitles(video, subtitles);
    }

    // mpv reads the file before it answers, so don't hold up the main thread.
    let app = app.clone();
    std::thread::spawn(move || {
        for path in subtitles {
            let notice = match player.add_subtitle(&path) {
                Ok(()) => Notice {
                    title: "Subtitles added",
                    detail: file_name(&path),
                },
                Err(_) if !player.is_file_loaded() => Notice {
                    title: "Open a video first",
                    detail: "Then drop the subtitles on it".into(),
                },
                Err(_) => Notice {
                    title: "Can't read subtitles",
                    detail: file_name(&path),
                },
            };
            let _ = app.emit(NOTICE_EVENT_NAME, notice);
        }
    });
    Ok(())
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        video::request_redraw(&window);
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
