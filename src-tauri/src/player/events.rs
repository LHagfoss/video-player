//! Turns mpv events into snapshot updates and typed webview events.

use super::{Chapter, Player, Track, error_string, ffi};
use crate::timing::TimingRecorder;
use serde::Serialize;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub const PLAYER_EVENT_NAME: &str = "player:event";

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PlayerEvent {
    TimePos {
        value: f64,
    },
    Duration {
        value: f64,
    },
    Paused {
        value: bool,
    },
    Volume {
        value: f64,
    },
    Muted {
        value: bool,
    },
    Eof {
        value: bool,
    },
    FileLoaded {
        path: Option<String>,
        filename: Option<String>,
    },
    VideoSize {
        width: i64,
        height: i64,
    },
    Tracks {
        value: Vec<Track>,
    },
    SubDelay {
        value: f64,
    },
    Speed {
        value: f64,
    },
    Chapters {
        value: Vec<Chapter>,
    },
    AbLoop {
        value: [Option<f64>; 2],
    },
    Ended,
}

pub(super) fn run_event_loop(player: &Player, app: &AppHandle, timing: &Arc<TimingRecorder>) {
    let (handle, state) = (&player.handle, &player.state);
    let mut last_time_emit = Instant::now() - Duration::from_secs(1);
    const TIME_THROTTLE: Duration = Duration::from_millis(100);

    loop {
        if player.shutting_down.load(Ordering::Relaxed) {
            break;
        }
        let ev = unsafe { ffi::mpv_wait_event(handle.0, 0.5) };
        if ev.is_null() {
            continue;
        }
        let ev = unsafe { &*ev };
        match ev.event_id {
            ffi::MPV_EVENT_NONE => {}
            ffi::MPV_EVENT_SHUTDOWN => break,
            ffi::MPV_EVENT_START_FILE => {
                player.file_loaded.store(false, Ordering::SeqCst);
                state.lock().unwrap().error = None;
            }
            ffi::MPV_EVENT_FILE_LOADED => {
                player.file_loaded.store(true, Ordering::SeqCst);
                timing.mark_file_loaded();
                let (path, filename) = {
                    let mut s = state.lock().unwrap();
                    s.has_file = true;
                    s.eof = false;
                    (s.path.clone(), s.filename.clone())
                };
                let _ = app.emit(
                    PLAYER_EVENT_NAME,
                    PlayerEvent::FileLoaded { path, filename },
                );
                player.add_pending_subtitles();
            }
            ffi::MPV_EVENT_END_FILE => {
                if !ev.data.is_null() {
                    let end = unsafe { &*(ev.data.cast::<ffi::mpv_event_end_file>()) };
                    if end.reason == ffi::MPV_END_FILE_REASON_ERROR {
                        state.lock().unwrap().error = Some(error_string(end.error));
                        player.pending_subtitles.lock().unwrap().clear();
                    }
                }
                let _ = app.emit(PLAYER_EVENT_NAME, PlayerEvent::Ended);
            }
            ffi::MPV_EVENT_SEEK | ffi::MPV_EVENT_PLAYBACK_RESTART => {
                // Allow the next time-pos update immediately after a seek.
                last_time_emit = Instant::now() - TIME_THROTTLE;
                if ev.event_id == ffi::MPV_EVENT_PLAYBACK_RESTART {
                    *player.restarts.lock().unwrap() += 1;
                    player.restarted.notify_all();
                }
            }
            ffi::MPV_EVENT_PROPERTY_CHANGE => {
                if ev.data.is_null() {
                    continue;
                }
                let prop = unsafe { &*(ev.data.cast::<ffi::mpv_event_property>()) };
                if prop.data.is_null() || prop.format == ffi::MPV_FORMAT_NONE {
                    continue;
                }
                match ev.reply_userdata {
                    1 => {
                        let val = unsafe { *(prop.data.cast::<f64>()) };
                        state.lock().unwrap().time_pos = val;
                        if last_time_emit.elapsed() >= TIME_THROTTLE {
                            last_time_emit = Instant::now();
                            let _ =
                                app.emit(PLAYER_EVENT_NAME, PlayerEvent::TimePos { value: val });
                        }
                    }
                    2 => {
                        let val = unsafe { *(prop.data.cast::<f64>()) };
                        state.lock().unwrap().duration = val;
                        let _ = app.emit(PLAYER_EVENT_NAME, PlayerEvent::Duration { value: val });
                    }
                    3 => {
                        let val = unsafe { *(prop.data.cast::<c_int>()) } != 0;
                        let time_pos = {
                            let mut s = state.lock().unwrap();
                            s.paused = val;
                            s.time_pos
                        };
                        let _ = app.emit(PLAYER_EVENT_NAME, PlayerEvent::Paused { value: val });
                        let _ =
                            app.emit(PLAYER_EVENT_NAME, PlayerEvent::TimePos { value: time_pos });
                    }
                    4 => {
                        let val = unsafe { *(prop.data.cast::<f64>()) };
                        state.lock().unwrap().volume = val;
                        let _ = app.emit(PLAYER_EVENT_NAME, PlayerEvent::Volume { value: val });
                    }
                    5 => {
                        let val = unsafe { *(prop.data.cast::<c_int>()) } != 0;
                        state.lock().unwrap().muted = val;
                        let _ = app.emit(PLAYER_EVENT_NAME, PlayerEvent::Muted { value: val });
                    }
                    6 => {
                        let val = unsafe { *(prop.data.cast::<c_int>()) } != 0;
                        state.lock().unwrap().eof = val;
                        let _ = app.emit(PLAYER_EVENT_NAME, PlayerEvent::Eof { value: val });
                    }
                    7 => {
                        let s = read_c_string(prop.data);
                        // The title bar hides it, but Mission Control and the Window
                        // menu show it.
                        if let (Some(name), Some(win)) = (&s, app.get_webview_window("main")) {
                            let _ = win.set_title(name);
                        }
                        state.lock().unwrap().filename = s;
                    }
                    8 => {
                        let s = read_c_string(prop.data);
                        state.lock().unwrap().path = s;
                    }
                    id @ (9 | 10) => {
                        let val = unsafe { *(prop.data.cast::<i64>()) };
                        let (width, height) = {
                            let mut s = state.lock().unwrap();
                            if id == 9 {
                                s.video_width = val;
                            } else {
                                s.video_height = val;
                            }
                            (s.video_width, s.video_height)
                        };
                        if width > 0 && height > 0 {
                            if let Some(win) = app.get_webview_window("main") {
                                crate::video::set_window_aspect_ratio(
                                    &win,
                                    width as f64,
                                    height as f64,
                                    true,
                                );
                            }
                            let _ = app
                                .emit(PLAYER_EVENT_NAME, PlayerEvent::VideoSize { width, height });
                        }
                    }
                    11 => {
                        // mpv prints the list as JSON when asked for a string.
                        let value =
                            Track::parse_list(&read_c_string(prop.data).unwrap_or_default());
                        state.lock().unwrap().tracks.clone_from(&value);
                        let _ = app.emit(PLAYER_EVENT_NAME, PlayerEvent::Tracks { value });
                    }
                    12 => {
                        let val = unsafe { *(prop.data.cast::<f64>()) };
                        state.lock().unwrap().sub_delay = val;
                        let _ = app.emit(PLAYER_EVENT_NAME, PlayerEvent::SubDelay { value: val });
                    }
                    13 => {
                        let val = unsafe { *(prop.data.cast::<f64>()) };
                        state.lock().unwrap().speed = val;
                        let _ = app.emit(PLAYER_EVENT_NAME, PlayerEvent::Speed { value: val });
                    }
                    14 => {
                        let value =
                            Chapter::parse_list(&read_c_string(prop.data).unwrap_or_default());
                        state.lock().unwrap().chapters.clone_from(&value);
                        let _ = app.emit(PLAYER_EVENT_NAME, PlayerEvent::Chapters { value });
                    }
                    id @ (15 | 16) => {
                        let end = read_c_string(prop.data).and_then(|s| s.parse().ok());
                        let value = {
                            let mut s = state.lock().unwrap();
                            s.ab_loop[usize::from(id == 16)] = end;
                            s.ab_loop
                        };
                        let _ = app.emit(PLAYER_EVENT_NAME, PlayerEvent::AbLoop { value });
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn read_c_string(data: *mut c_void) -> Option<String> {
    let ptr = unsafe { *(data.cast::<*const c_char>()) };
    if ptr.is_null() {
        return None;
    }
    Some(
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned(),
    )
}
