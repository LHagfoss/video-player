mod cli;
mod commands;
mod control;
mod default_player;
mod doctor;
mod folder;
mod glass;
mod haptics;
mod open;
mod open_panel;
mod player;
mod settings;
mod timing;
mod video;
mod window_shot;

use cli::CliAction;
use commands::AppState;
use control::{client, server};
use player::Player;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{DragDropEvent, Emitter, Manager, WindowEvent};
use timing::TimingRecorder;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let process_start = Instant::now();

    let action = match cli::parse_args() {
        Ok(a) => a,
        Err(e) => {
            e.print(std::env::args().any(|a| a == "--json"));
            std::process::exit(e.code);
        }
    };

    let (initial_file, bench_mode, bench_json): (Option<PathBuf>, bool, bool) = match action {
        CliAction::Help => {
            println!("{}", cli::usage());
            return;
        }
        CliAction::Doctor { json } => {
            doctor::run(json);
            return;
        }
        CliAction::Ctl { request, json } => {
            std::process::exit(client::run_ctl(&request, json));
        }
        CliAction::Bench { file, json } => (Some(file), true, json),
        CliAction::Run { file } => {
            // One player at a time: hand the file to the one already open. A
            // second copy started by macOS itself (parent 1) has no arguments;
            // its file arrives later, as an event.
            if file.is_some() || std::os::unix::process::parent_id() != 1 {
                match client::forward_open(file.clone()) {
                    Ok(true) => return,
                    Ok(false) => {}
                    Err(e) => {
                        e.print(false);
                        std::process::exit(e.code);
                    }
                }
            }
            (file, false, false)
        }
    };

    let timing = Arc::new(TimingRecorder::new(process_start, bench_mode, bench_json));
    // On macOS cold launch (Finder "Open With" / `open -a`), `RunEvent::Opened`
    // fires BEFORE `RuntimeRunEvent::Ready` (when `.setup()` runs). Buffer the
    // path here so `.setup()` picks it up immediately.
    let pending_open: Arc<Mutex<Option<PathBuf>>> = Arc::new(Mutex::new(None));
    let setup_pending_open = Arc::clone(&pending_open);

    // mpv starts while AppKit builds the window.
    let player_thread = std::thread::spawn(Player::new);

    let app = tauri::Builder::default()
        // `open_panel::install_menu` sets the menu; don't build one to replace.
        .enable_macos_default_menu(false)
        .setup(move |app| {
            let handle = app.handle().clone();
            let player = player_thread
                .join()
                .unwrap_or_else(|_| Err("mpv failed to start".into()))
                .and_then(|player| {
                    player.start_events(handle.clone(), Arc::clone(&timing))?;
                    Ok(player)
                })
                .map_err(std::io::Error::other)?;

            let window = app
                .get_webview_window("main")
                .ok_or_else(|| std::io::Error::other("missing main window"))?;

            // 1. Attach native video surface under WKWebView.
            video::attach_video_surface(&window, Arc::clone(&player), Arc::clone(&timing), handle)
                .map_err(std::io::Error::other)?;

            // 2. Attach native glass container between video surface and WKWebView.
            glass::init_glass_layer(&window).map_err(std::io::Error::other)?;

            if !bench_mode
                && let Err(e) = player.enable_resume(&app.path().app_data_dir()?.join("positions"))
            {
                eprintln!("[resume] {e}");
            }

            // 3. Load initial file immediately — never wait for JS/webview.
            let initial_file =
                initial_file.or_else(|| setup_pending_open.lock().ok().and_then(|mut g| g.take()));
            let has_initial = initial_file.is_some();
            if let Some(ref file) = initial_file
                && let Err(e) = player.load_file(file)
            {
                eprintln!("[player] failed to load initial file: {e}");
            }

            // 4. Show the window, without traffic lights when opening straight into
            // a video. Everything below can wait.
            if has_initial {
                video::set_chrome_visible(&window, false);
            }
            window.show()?;
            timing.mark_window_shown();

            let settings =
                settings::SettingsStore::load(app.path().app_config_dir()?.join("settings.json"));
            if let Err(e) = player.set_sub_scale(settings.get().sub_scale) {
                eprintln!("[settings] {e}");
            }
            app.manage(settings);

            app.manage(player::Thumbnailer::default());
            app.manage(AppState {
                player: Arc::clone(&player),
                timing: Arc::clone(&timing),
            });

            if let Err(e) = video::install_pinch(&window, Arc::clone(&player)) {
                eprintln!("[pinch] {e}");
            }

            // Let `vidp ctl` and later `vidp <file>` runs reach this one.
            if !bench_mode {
                match server::start(app.handle().clone()) {
                    Ok(socket) => {
                        app.manage(socket);
                    }
                    Err(e) => eprintln!("[control] no control socket: {e}"),
                }
            }

            // Handle file drag-and-drop onto the window.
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
                    && let Err(e) = open::open_paths(&drop_handle, paths.clone())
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
            commands::player_set_track,
            commands::is_default_player,
            commands::make_default_player,
            commands::haptic,
            commands::player_set_speed,
            commands::player_ab_loop,
            commands::player_toggle_repeat,
            commands::player_step_frame,
            commands::player_step_chapter,
            commands::player_step_file,
            commands::player_screenshot,
            commands::thumbnail,
            commands::thumbnails_close,
            commands::toggle_mini_player,
            commands::toggle_float,
            commands::ui_ready,
        ])
        .build(tauri::generate_context!())
        .expect("error while building VidP");

    app.run(move |app_handle, event| {
        if let tauri::RunEvent::Ready = event
            && let Some(window) = app_handle.get_webview_window("main")
        {
            let _ = window.set_focus();
            video::request_redraw(&window);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = &pending_open;
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { ref urls } = event {
            let paths: Vec<PathBuf> = urls.iter().filter_map(|u| u.to_file_path().ok()).collect();
            if paths.is_empty() {
                return;
            }
            if app_handle.try_state::<AppState>().is_some() {
                if let Err(e) = open::open_paths(app_handle, paths) {
                    eprintln!("[open] {e}");
                }
                if let Some(window) = app_handle.get_webview_window("main") {
                    video::set_chrome_visible(&window, false);
                }
                open::show_window(app_handle);
            } else if let Ok(mut slot) = pending_open.lock() {
                *slot = paths.into_iter().next();
            }
        }
        if let tauri::RunEvent::Exit = event
            && let Some(state) = app_handle.try_state::<AppState>()
        {
            if let Some(socket) = app_handle.try_state::<server::ControlSocket>() {
                socket.stop();
            }
            state.player.shutdown();
        }
    });
}
