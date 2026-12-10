//! The app side of the control socket.

use super::{Request, Response, SeekTarget, socket_path};
use crate::commands::AppState;
use crate::open;
use crate::player::Player;
use crate::window_shot;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use std::{fs, io, thread};
use tauri::{AppHandle, Manager};

const MAX_REQUEST_BYTES: u64 = 64 * 1024;
const IDLE_TIMEOUT: Duration = Duration::from_secs(5);

/// The socket file this process owns; `stop` removes it.
pub struct ControlSocket(PathBuf);

impl ControlSocket {
    pub fn stop(&self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Listens in the background. Fails when another VidP already listens there.
pub fn start(app: AppHandle) -> io::Result<ControlSocket> {
    let path = socket_path();
    let listener = match UnixListener::bind(&path) {
        Err(e) if e.kind() == io::ErrorKind::AddrInUse => {
            if UnixStream::connect(&path).is_ok() {
                return Err(e);
            }
            // Nobody answers: left behind by a crash.
            fs::remove_file(&path)?;
            UnixListener::bind(&path)?
        }
        other => other?,
    };
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;

    thread::Builder::new()
        .name("control".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let app = app.clone();
                thread::spawn(move || {
                    if let Err(e) = serve(stream, &app) {
                        eprintln!("[control] {e}");
                    }
                });
            }
        })?;
    Ok(ControlSocket(path))
}

fn serve(mut stream: UnixStream, app: &AppHandle) -> io::Result<()> {
    stream.set_read_timeout(Some(IDLE_TIMEOUT))?;
    stream.set_write_timeout(Some(IDLE_TIMEOUT))?;
    let mut line = String::new();
    BufReader::new((&stream).take(MAX_REQUEST_BYTES)).read_line(&mut line)?;
    if line.is_empty() {
        // Just a check that we are here.
        return Ok(());
    }

    let request = serde_json::from_str::<Request>(&line);
    let quit = matches!(request, Ok(Request::Quit));
    let response = match request
        .map_err(|e| format!("bad request: {e}"))
        .and_then(|r| handle(app, r))
    {
        Ok(result) => Response {
            ok: true,
            result: Some(result).filter(|r| !r.is_null()),
            error: None,
        },
        Err(error) => Response {
            ok: false,
            result: None,
            error: Some(error),
        },
    };
    let mut answer = serde_json::to_vec(&response)?;
    answer.push(b'\n');
    let written = stream.write_all(&answer);
    if quit {
        app.exit(0);
    }
    written
}

fn handle(app: &AppHandle, request: Request) -> Result<Value, String> {
    let state = app
        .try_state::<AppState>()
        .ok_or("VidP is still starting")?;
    let player = &state.player;
    let done = Value::Null;

    match request {
        Request::Status => Ok(status(app, player)),
        Request::Open { path } => {
            if let Some(path) = path {
                open::open_paths(app, vec![path])?;
            }
            open::show_window(app);
            Ok(done)
        }
        Request::Quit => Ok(done),
        Request::Volume { percent } => player.set_volume(percent).map(|()| done),
        Request::WindowShot { path } => {
            window_shot::save(app, &path)?;
            Ok(json!({ "path": path }))
        }
        // Everything below acts on the open video.
        _ if !player.is_file_loaded() => Err("no video is open".into()),
        Request::Play => player.set_pause(false).map(|()| done),
        Request::Pause => player.set_pause(true).map(|()| done),
        Request::Toggle => player
            .toggle_pause()
            .map(|paused| json!({ "paused": paused })),
        Request::Seek { to } => seek(player, to).map(|()| done),
        Request::Track { kind, id } => player.set_track(kind, id).map(|()| done),
        Request::SubAdd { path } => player.add_subtitle(&path).map(|()| done),
        Request::SubDelay { seconds } => player
            .set_string("sub-delay", &format!("{seconds:.3}"))
            .map(|()| done),
        Request::Screenshot { path } => {
            player.command_sync(&["screenshot-to-file", &path.to_string_lossy(), "subtitles"])?;
            Ok(json!({ "path": path }))
        }
    }
}

fn seek(player: &Player, to: SeekTarget) -> Result<(), String> {
    let (amount, flags) = match to {
        SeekTarget::Absolute(s) => (s, "absolute+exact"),
        SeekTarget::Relative(s) => (s, "relative+exact"),
        SeekTarget::Percent(p) => (p, "absolute-percent+exact"),
    };
    player.seek_and_wait(amount, flags)
}

/// Part of the CLI's stable `--json` output: add keys, don't rename them.
/// Reads mpv directly, so it reflects a command that just returned.
fn status(app: &AppHandle, player: &Arc<Player>) -> Value {
    let loaded = player.is_file_loaded();
    let number = |name: &str| player.get_f64(name);
    let flag = |name: &str| player.get_flag(name).unwrap_or(false);
    let snapshot = player.snapshot();
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "pid": std::process::id(),
        "path": player.get_string("path").filter(|_| loaded),
        "filename": player.get_string("filename").filter(|_| loaded),
        "time_pos": number("time-pos").filter(|_| loaded),
        "duration": number("duration").filter(|_| loaded),
        "paused": flag("pause"),
        "seeking": flag("seeking"),
        "eof": flag("eof-reached"),
        "volume": number("volume"),
        "muted": flag("mute"),
        "sub_delay": number("sub-delay"),
        "hwdec": player.get_string("hwdec-current"),
        "video": loaded.then(|| json!({
            "width": snapshot.video_width,
            "height": snapshot.video_height,
        })),
        "tracks": player.tracks(),
        "error": snapshot.error,
        "window": window_status(app),
    })
}

fn window_status(app: &AppHandle) -> Option<Value> {
    let window = app.get_webview_window("main")?;
    let scale = window.scale_factor().ok()?;
    let size = window.inner_size().ok()?.to_logical::<f64>(scale);
    let position = window.outer_position().ok()?.to_logical::<f64>(scale);
    Some(json!({
        "x": position.x,
        "y": position.y,
        "width": size.width,
        "height": size.height,
        "scale": scale,
        "visible": window.is_visible().ok()?,
        "focused": window.is_focused().ok()?,
        "fullscreen": window.is_fullscreen().ok()?,
    }))
}
