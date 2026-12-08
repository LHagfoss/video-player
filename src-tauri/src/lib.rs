mod cli;
mod commands;
mod glass;
mod player;
mod timing;
mod video;

use cli::CliAction;
use commands::AppState;
use player::Player;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use tauri::{DragDropEvent, Manager, WindowEvent};
use timing::TimingRecorder;

#[derive(Serialize)]
struct DoctorInfo {
    mpv_api_version: String,
    os: &'static str,
    arch: &'static str,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let process_start = Instant::now();

    let action = match cli::parse_args() {
        Ok(a) => a,
        Err(msg) => {
            eprintln!("error: {msg}");
            std::process::exit(1);
        }
    };

    let (initial_file, bench_mode, bench_json): (Option<PathBuf>, bool, bool) = match action {
        CliAction::Help => {
            println!("{}", cli::usage());
            return;
        }
        CliAction::Doctor { json } => {
            let (maj, min) = Player::api_version();
            let info = DoctorInfo {
                mpv_api_version: format!("{maj}.{min}"),
                os: std::env::consts::OS,
                arch: std::env::consts::ARCH,
            };
            if json {
                println!("{}", serde_json::to_string(&info).unwrap());
            } else {
                println!(
                    "libmpv API: {}\nplatform: {}/{}",
                    info.mpv_api_version, info.os, info.arch
                );
            }
            return;
        }
        CliAction::Bench { file, json } => (Some(file), true, json),
        CliAction::Run { file } => (file, false, false),
    };

    let timing = Arc::new(TimingRecorder::new(process_start, bench_mode, bench_json));

    let app = tauri::Builder::default()
        .setup(move |app| {
            let handle = app.handle().clone();
            let player =
                Player::new(handle.clone(), Arc::clone(&timing)).map_err(std::io::Error::other)?;

            let window = app
                .get_webview_window("main")
                .ok_or_else(|| std::io::Error::other("missing main window"))?;

            // 1. Attach native video surface under WKWebView.
            video::attach_video_surface(&window, Arc::clone(&player), Arc::clone(&timing), handle)
                .map_err(std::io::Error::other)?;

            // 2. Attach native glass container between video surface and WKWebView.
            glass::init_glass_layer(&window).map_err(std::io::Error::other)?;

            // 3. Load initial file immediately — never wait for JS/webview.
            let has_initial = initial_file.is_some();
            if let Some(ref file) = initial_file
                && let Err(e) = player.load_file(file)
            {
                eprintln!("[player] failed to load initial file: {e}");
            }

            // 4. Hide traffic lights at rest when opening directly into a video.
            if has_initial {
                video::set_chrome_visible(&window, false);
            }

            app.manage(AppState {
                player: Arc::clone(&player),
                timing: Arc::clone(&timing),
            });

            // Handle file drag-and-drop onto the window.
            let drop_player = Arc::clone(&player);
            window.on_window_event(move |event| {
                if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event
                    && let Some(first) = paths.first()
                    && let Err(e) = drop_player.load_file(first)
                {
                    eprintln!("[player] failed to load dropped file: {e}");
                }
            });

            // Show window now that native black background + video layer are attached.
            let _ = window.show();
            timing.mark_window_shown();

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::player_snapshot,
            commands::player_load,
            commands::player_toggle_pause,
            commands::player_set_pause,
            commands::player_seek_relative,
            commands::player_seek_absolute,
            commands::player_set_volume,
            commands::player_set_mute,
            commands::player_toggle_mute,
            commands::set_glass_rects,
            commands::set_chrome_visible,
            commands::set_cursor_visible,
            commands::toggle_fullscreen,
            commands::start_dragging,
            commands::ui_ready,
        ])
        .build(tauri::generate_context!())
        .expect("error while building video-player");

    app.run(|app_handle, event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { ref urls } = event
            && let Some(first) = urls.first()
            && let Ok(path) = first.to_file_path()
            && let Some(state) = app_handle.try_state::<AppState>()
        {
            let _ = state.player.load_file(&path);
        }
        if let tauri::RunEvent::Exit = event
            && let Some(state) = app_handle.try_state::<AppState>()
        {
            state.player.shutdown();
        }
    });
}
