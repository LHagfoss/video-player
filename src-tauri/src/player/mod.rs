pub mod ffi;

use crate::timing::TimingRecorder;
use serde::Serialize;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub const PLAYER_EVENT_NAME: &str = "player:event";

#[derive(Debug, Clone, Serialize)]
pub struct PlayerSnapshot {
    pub path: Option<String>,
    pub filename: Option<String>,
    pub time_pos: f64,
    pub duration: f64,
    pub paused: bool,
    pub volume: f64,
    pub muted: bool,
    pub eof: bool,
    pub video_width: i64,
    pub video_height: i64,
    pub has_file: bool,
}

impl Default for PlayerSnapshot {
    fn default() -> Self {
        Self {
            path: None,
            filename: None,
            time_pos: 0.0,
            duration: 0.0,
            paused: true,
            volume: 100.0,
            muted: false,
            eof: false,
            video_width: 0,
            video_height: 0,
            has_file: false,
        }
    }
}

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
    Ended,
}

struct MpvHandlePtr(*mut ffi::mpv_handle);
unsafe impl Send for MpvHandlePtr {}
unsafe impl Sync for MpvHandlePtr {}

/// Buffers `load_file` requests until the native `mpv_render_context` is created.
/// Per libmpv's `render.h`, video initialization fails (leaving audio-only playback)
/// if `loadfile` starts before `mpv_render_context_create()` completes.
struct PendingLoadGate {
    inner: Mutex<LoadGateState>,
}

struct LoadGateState {
    ready: bool,
    pending: Option<PathBuf>,
}

impl PendingLoadGate {
    fn new() -> Self {
        Self {
            inner: Mutex::new(LoadGateState {
                ready: false,
                pending: None,
            }),
        }
    }

    fn request(&self, path: &Path) -> bool {
        let mut g = self.inner.lock().unwrap();
        if g.ready {
            true
        } else {
            g.pending = Some(path.to_path_buf());
            false
        }
    }

    fn mark_ready(&self) -> Option<PathBuf> {
        let mut g = self.inner.lock().unwrap();
        g.ready = true;
        g.pending.take()
    }

    fn mark_unready(&self) {
        let mut g = self.inner.lock().unwrap();
        g.ready = false;
    }
}

pub struct Player {
    handle: MpvHandlePtr,
    state: Arc<Mutex<PlayerSnapshot>>,
    file_loaded: Arc<AtomicBool>,
    shutting_down: Arc<AtomicBool>,
    load_gate: PendingLoadGate,
}

impl Player {
    pub fn api_version() -> (u32, u32) {
        let v = unsafe { ffi::mpv_client_api_version() };
        (((v >> 16) & 0xffff) as u32, (v & 0xffff) as u32)
    }

    pub fn new(app: AppHandle, timing: Arc<TimingRecorder>) -> Result<Arc<Self>, String> {
        unsafe {
            // libmpv requires LC_NUMERIC=C on POSIX.
            let c_locale = CString::new("C").unwrap();
            unsafe extern "C" {
                fn setlocale(category: c_int, locale: *const c_char) -> *const c_char;
            }
            const LC_NUMERIC: c_int = 4;
            setlocale(LC_NUMERIC, c_locale.as_ptr());
        }

        let handle = unsafe { ffi::mpv_create() };
        if handle.is_null() {
            return Err("mpv_create returned null".into());
        }

        let options = [
            ("vo", "libmpv"),
            ("hwdec", "auto-safe"),
            ("keep-open", "yes"),
            ("idle", "yes"),
            ("input-default-bindings", "no"),
            ("input-vo-keyboard", "no"),
            ("osc", "no"),
            ("osd-level", "0"),
            ("audio-display", "no"),
            // Subtitle delay fixes one file; don't carry it into the next.
            ("reset-on-next-file", "sub-delay"),
            ("terminal", "no"),
        ];

        for (k, v) in options {
            set_option(handle, k, v)?;
        }

        let err = unsafe { ffi::mpv_initialize(handle) };
        if err < 0 {
            unsafe { ffi::mpv_terminate_destroy(handle) };
            return Err(format!("mpv_initialize failed: {}", error_string(err)));
        }

        observe(handle, 1, "time-pos", ffi::MPV_FORMAT_DOUBLE);
        observe(handle, 2, "duration", ffi::MPV_FORMAT_DOUBLE);
        observe(handle, 3, "pause", ffi::MPV_FORMAT_FLAG);
        observe(handle, 4, "volume", ffi::MPV_FORMAT_DOUBLE);
        observe(handle, 5, "mute", ffi::MPV_FORMAT_FLAG);
        observe(handle, 6, "eof-reached", ffi::MPV_FORMAT_FLAG);
        observe(handle, 7, "filename", ffi::MPV_FORMAT_STRING);
        observe(handle, 8, "path", ffi::MPV_FORMAT_STRING);
        observe(handle, 9, "dwidth", ffi::MPV_FORMAT_INT64);
        observe(handle, 10, "dheight", ffi::MPV_FORMAT_INT64);

        let state = Arc::new(Mutex::new(PlayerSnapshot::default()));
        let file_loaded = Arc::new(AtomicBool::new(false));
        let shutting_down = Arc::new(AtomicBool::new(false));

        let player = Arc::new(Self {
            handle: MpvHandlePtr(handle),
            state: Arc::clone(&state),
            file_loaded: Arc::clone(&file_loaded),
            shutting_down: Arc::clone(&shutting_down),
            load_gate: PendingLoadGate::new(),
        });

        let event_handle = MpvHandlePtr(handle);
        let event_state = Arc::clone(&state);
        let event_loaded = Arc::clone(&file_loaded);
        let event_shutdown = Arc::clone(&shutting_down);

        thread::Builder::new()
            .name("mpv-events".into())
            .spawn(move || {
                run_event_loop(
                    event_handle,
                    app,
                    event_state,
                    event_loaded,
                    event_shutdown,
                    timing,
                );
            })
            .map_err(|e| format!("failed to spawn mpv event thread: {e}"))?;

        Ok(player)
    }

    pub fn raw_handle(&self) -> *mut ffi::mpv_handle {
        self.handle.0
    }

    pub fn is_file_loaded(&self) -> bool {
        self.file_loaded.load(Ordering::Relaxed)
    }

    pub fn snapshot(&self) -> PlayerSnapshot {
        self.state.lock().unwrap().clone()
    }

    pub fn load_file(&self, path: &Path) -> Result<(), String> {
        if !self.load_gate.request(path) {
            return Ok(());
        }
        self.load_file_now(path)
    }

    fn load_file_now(&self, path: &Path) -> Result<(), String> {
        let path_str = path.to_string_lossy();
        self.command(&["loadfile", &path_str, "replace"])?;
        // Async command so calling from CAOpenGLLayer::copyCGLContextForPixelFormat
        // never blocks the main thread waiting on mpv's core lock.
        self.command(&["set", "pause", "no"])?;
        Ok(())
    }

    pub fn mark_render_ready(&self) {
        if let Some(path) = self.load_gate.mark_ready()
            && let Err(e) = self.load_file_now(&path)
        {
            eprintln!(
                "[player] failed to load buffered file {}: {e}",
                path.display()
            );
        }
    }

    pub fn mark_render_unready(&self) {
        self.load_gate.mark_unready();
    }

    pub fn toggle_pause(&self) -> Result<bool, String> {
        let mut paused: c_int = 0;
        let err = unsafe {
            ffi::mpv_get_property(
                self.handle.0,
                c"pause".as_ptr(),
                ffi::MPV_FORMAT_FLAG,
                (&raw mut paused).cast::<c_void>(),
            )
        };
        check_err(err, "get pause")?;
        let next = paused == 0;
        self.set_pause(next)?;
        Ok(next)
    }

    pub fn set_pause(&self, paused: bool) -> Result<(), String> {
        if !paused {
            let mut eof: c_int = 0;
            let err = unsafe {
                ffi::mpv_get_property(
                    self.handle.0,
                    c"eof-reached".as_ptr(),
                    ffi::MPV_FORMAT_FLAG,
                    (&raw mut eof).cast::<c_void>(),
                )
            };
            if err >= 0 && eof != 0 {
                // Queue the seek in mpv before unpausing the kept-open file.
                let args = [
                    c"seek".as_ptr(),
                    c"0".as_ptr(),
                    c"absolute+exact".as_ptr(),
                    ptr::null(),
                ];
                let err = unsafe { ffi::mpv_command(self.handle.0, args.as_ptr()) };
                check_err(err, "seek to start")?;
            }
        }
        let mut flag: c_int = i32::from(paused);
        let err = unsafe {
            ffi::mpv_set_property(
                self.handle.0,
                c"pause".as_ptr(),
                ffi::MPV_FORMAT_FLAG,
                (&raw mut flag).cast::<c_void>(),
            )
        };
        check_err(err, "set pause")
    }

    pub fn seek_relative(&self, seconds: f64) -> Result<(), String> {
        let sec_str = format!("{seconds:.3}");
        self.command(&["seek", &sec_str, "relative"])
    }

    pub fn seek_absolute(&self, seconds: f64) -> Result<(), String> {
        let clamped = seconds.max(0.0);
        let sec_str = format!("{clamped:.3}");
        self.command(&["seek", &sec_str, "absolute", "exact"])
    }

    pub fn set_volume(&self, volume: f64) -> Result<(), String> {
        let mut clamped = volume.clamp(0.0, 150.0);
        let name = CString::new("volume").unwrap();
        let err = unsafe {
            ffi::mpv_set_property(
                self.handle.0,
                name.as_ptr(),
                ffi::MPV_FORMAT_DOUBLE,
                (&raw mut clamped).cast::<c_void>(),
            )
        };
        check_err(err, "set volume")
    }

    pub fn set_mute(&self, muted: bool) -> Result<(), String> {
        let mut flag: c_int = i32::from(muted);
        let name = CString::new("mute").unwrap();
        let err = unsafe {
            ffi::mpv_set_property(
                self.handle.0,
                name.as_ptr(),
                ffi::MPV_FORMAT_FLAG,
                (&raw mut flag).cast::<c_void>(),
            )
        };
        check_err(err, "set mute")
    }

    pub fn toggle_mute(&self) -> Result<bool, String> {
        let next = !self.state.lock().unwrap().muted;
        self.set_mute(next)?;
        Ok(next)
    }

    pub fn set_video_aspect(&self, ratio: &str) -> Result<(), String> {
        let name = CString::new("video-aspect-override").unwrap();
        let val = CString::new(ratio).map_err(|e| e.to_string())?;
        let err =
            unsafe { ffi::mpv_set_property_string(self.handle.0, name.as_ptr(), val.as_ptr()) };
        check_err(err, "set video-aspect-override")
    }

    pub fn set_sub_scale(&self, scale: f64) -> Result<(), String> {
        self.command(&["set", "sub-scale", &format!("{scale:.2}")])
    }

    pub fn set_sub_delay(&self, seconds: f64) -> Result<(), String> {
        self.command(&["set", "sub-delay", &format!("{seconds:.2}")])
    }

    pub fn command(&self, args: &[&str]) -> Result<(), String> {
        let c_args: Vec<CString> = args
            .iter()
            .map(|s| CString::new(*s).map_err(|e| e.to_string()))
            .collect::<Result<_, _>>()?;
        let mut ptrs: Vec<*const c_char> = c_args.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(ptr::null());

        let err = unsafe { ffi::mpv_command_async(self.handle.0, 0, ptrs.as_ptr()) };
        check_err(err, args.first().copied().unwrap_or("command"))
    }

    pub fn shutdown(&self) {
        if !self.shutting_down.swap(true, Ordering::SeqCst) {
            unsafe {
                ffi::mpv_wakeup(self.handle.0);
            }
        }
    }
}

fn run_event_loop(
    handle: MpvHandlePtr,
    app: AppHandle,
    state: Arc<Mutex<PlayerSnapshot>>,
    file_loaded: Arc<AtomicBool>,
    shutting_down: Arc<AtomicBool>,
    timing: Arc<TimingRecorder>,
) {
    let mut last_time_emit = Instant::now() - Duration::from_secs(1);
    const TIME_THROTTLE: Duration = Duration::from_millis(100);

    loop {
        if shutting_down.load(Ordering::Relaxed) {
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
            ffi::MPV_EVENT_FILE_LOADED => {
                file_loaded.store(true, Ordering::SeqCst);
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
            }
            ffi::MPV_EVENT_END_FILE => {
                let _ = app.emit(PLAYER_EVENT_NAME, PlayerEvent::Ended);
            }
            ffi::MPV_EVENT_SEEK | ffi::MPV_EVENT_PLAYBACK_RESTART => {
                // Allow the next time-pos update immediately after a seek.
                last_time_emit = Instant::now() - TIME_THROTTLE;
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
                        state.lock().unwrap().filename = s;
                    }
                    8 => {
                        let s = read_c_string(prop.data);
                        state.lock().unwrap().path = s;
                    }
                    9 => {
                        let w = unsafe { *(prop.data.cast::<i64>()) };
                        let h = {
                            let mut s = state.lock().unwrap();
                            s.video_width = w;
                            s.video_height
                        };
                        if w > 0 && h > 0 {
                            if let Some(win) = app.get_webview_window("main") {
                                crate::video::set_window_aspect_ratio(
                                    &win, w as f64, h as f64, true,
                                );
                            }
                            let _ = app.emit(
                                PLAYER_EVENT_NAME,
                                PlayerEvent::VideoSize {
                                    width: w,
                                    height: h,
                                },
                            );
                        }
                    }
                    10 => {
                        let h = unsafe { *(prop.data.cast::<i64>()) };
                        let w = {
                            let mut s = state.lock().unwrap();
                            s.video_height = h;
                            s.video_width
                        };
                        if w > 0 && h > 0 {
                            if let Some(win) = app.get_webview_window("main") {
                                crate::video::set_window_aspect_ratio(
                                    &win, w as f64, h as f64, true,
                                );
                            }
                            let _ = app.emit(
                                PLAYER_EVENT_NAME,
                                PlayerEvent::VideoSize {
                                    width: w,
                                    height: h,
                                },
                            );
                        }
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

fn set_option(handle: *mut ffi::mpv_handle, key: &str, val: &str) -> Result<(), String> {
    let k = CString::new(key).unwrap();
    let v = CString::new(val).unwrap();
    let err = unsafe { ffi::mpv_set_option_string(handle, k.as_ptr(), v.as_ptr()) };
    check_err(err, key)
}

fn observe(handle: *mut ffi::mpv_handle, id: u64, name: &str, format: c_int) {
    let c_name = CString::new(name).unwrap();
    unsafe {
        ffi::mpv_observe_property(handle, id, c_name.as_ptr(), format);
    }
}

fn error_string(err: c_int) -> String {
    let ptr = unsafe { ffi::mpv_error_string(err) };
    if ptr.is_null() {
        format!("mpv error {err}")
    } else {
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }
}

fn check_err(err: c_int, context: &str) -> Result<(), String> {
    if err < 0 {
        Err(format!("{context}: {}", error_string(err)))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_gate_buffers_until_render_ready() {
        let gate = PendingLoadGate::new();
        assert!(!gate.request(Path::new("/tmp/first.mp4")));
        assert!(!gate.request(Path::new("/tmp/second.mp4")));
        assert_eq!(gate.mark_ready(), Some(PathBuf::from("/tmp/second.mp4")));
        assert_eq!(gate.mark_ready(), None);
        assert!(gate.request(Path::new("/tmp/third.mp4")));
    }

    #[test]
    fn load_gate_rebuffers_after_unready() {
        let gate = PendingLoadGate::new();
        assert_eq!(gate.mark_ready(), None);
        assert!(gate.request(Path::new("/tmp/a.mp4")));
        gate.mark_unready();
        assert!(!gate.request(Path::new("/tmp/b.mp4")));
        assert_eq!(gate.mark_ready(), Some(PathBuf::from("/tmp/b.mp4")));
    }
}
