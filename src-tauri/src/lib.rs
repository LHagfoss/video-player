mod cli;
mod commands;
mod default_player;
mod glass;
mod open_panel;
mod player;
mod settings;
mod timing;
mod video;

use cli::CliAction;
use commands::AppState;
use player::Player;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{DragDropEvent, Emitter, Manager, WindowEvent};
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
    // On macOS cold launch (Finder "Open With" / `open -a`), `RunEvent::Opened`
    // fires BEFORE `RuntimeRunEvent::Ready` (when `.setup()` runs). Buffer the
    // path here so `.setup()` picks it up immediately.
    let pending_open: Arc<Mutex<Option<PathBuf>>> = Arc::new(Mutex::new(None));
    let setup_pending_open = Arc::clone(&pending_open);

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
            let initial_file =
                initial_file.or_else(|| setup_pending_open.lock().ok().and_then(|mut g| g.take()));
            let has_initial = initial_file.is_some();
            if let Some(ref file) = initial_file
                && let Err(e) = player.load_file(file)
            {
                eprintln!("[player] failed to load initial file: {e}");
            }

            let settings =
                settings::SettingsStore::load(app.path().app_config_dir()?.join("settings.json"));
            if let Err(e) = player.set_sub_scale(settings.get().sub_scale) {
                eprintln!("[settings] {e}");
            }
            app.manage(settings);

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
            let drop_handle = app.handle().clone();
            window.on_window_event(move |event| {
                let WindowEvent::DragDrop(drag) = event else {
                    return;
                };
                // Tell the welcome screen to light up its drop target.
                let hovering = matches!(
                    drag,
                    DragDropEvent::Enter { .. } | DragDropEvent::Over { .. }
                );
                let _ = drop_handle.emit(commands::DRAG_EVENT_NAME, hovering);
                if let DragDropEvent::Drop { paths, .. } = drag
                    && let Some(first) = paths.first()
                    && let Err(e) = drop_player.load_file(first)
                {
                    eprintln!("[player] failed to load dropped file: {e}");
                }
            });

            #[cfg(target_os = "macos")]
            {
                open_panel::install_menu(app.handle())?;
                let menu_window = window.clone();
                let menu_player = Arc::clone(&player);
                app.on_menu_event(move |handle, event| {
                    if event.id() == open_panel::MENU_SETTINGS_ID {
                        let _ = handle.emit(commands::SETTINGS_EVENT_NAME, ());
                        return;
                    }
                    if event.id() != open_panel::MENU_OPEN_ID {
                        return;
                    }
                    let (window, player) = (menu_window.clone(), Arc::clone(&menu_player));
                    // The panel blocks until closed, so keep it off the main thread.
                    std::thread::spawn(move || {
                        if let Err(e) = open_panel::open_and_load(&window, &player) {
                            eprintln!("[open] {e}");
                        }
                    });
                });
            }

            let _ = window;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::player_snapshot,
            commands::player_load,
            commands::open_video_dialog,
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
            commands::set_aspect_ratio,
            commands::settings_get,
            commands::settings_set,
            commands::player_set_sub_delay,
            commands::is_default_player,
            commands::make_default_player,
            commands::ui_ready,
        ])
        .build(tauri::generate_context!())
        .expect("error while building VidP");

    app.run(move |app_handle, event| {
        if let tauri::RunEvent::Ready = event {
            if let Some(window) = app_handle.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
                video::request_redraw(&window);
            }
            if let Some(state) = app_handle.try_state::<AppState>() {
                state.timing.mark_window_shown();
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = &pending_open;
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { ref urls } = event {
            for url in urls {
                if let Ok(path) = url.to_file_path() {
                    if let Some(state) = app_handle.try_state::<AppState>() {
                        if let Err(e) = state.player.load_file(&path) {
                            eprintln!("[open] failed to load {}: {e}", path.display());
                        }
                        if let Some(window) = app_handle.get_webview_window("main") {
                            video::set_chrome_visible(&window, false);
                            let _ = window.show();
                            let _ = window.set_focus();
                            video::request_redraw(&window);
                        }
                    } else if let Ok(mut slot) = pending_open.lock() {
                        *slot = Some(path);
                    }
                    break;
                }
            }
        }
        if let tauri::RunEvent::Exit = event
            && let Some(state) = app_handle.try_state::<AppState>()
        {
            state.player.shutdown();
        }
    });
}
