mod chapters;
mod events;
pub mod ffi;
mod load_gate;
mod properties;
mod resume;
mod thumbnails;
mod tracks;

pub use chapters::Chapter;
pub use thumbnails::Thumbnailer;
pub use tracks::{Track, TrackKind, is_subtitle_file};

use crate::timing::TimingRecorder;
use load_gate::PendingLoadGate;
use serde::Serialize;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use tauri::AppHandle;

/// How mpv picks a hardware decoder.
pub const HWDEC: &str = "auto-safe";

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
    pub tracks: Vec<Track>,
    pub sub_delay: f64,
    pub speed: f64,
    pub chapters: Vec<Chapter>,
    /// Both ends of the A–B loop, as far as they are set.
    pub ab_loop: [Option<f64>; 2],
    /// Why the last file failed to play, until the next one starts.
    pub error: Option<String>,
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
            tracks: Vec::new(),
            sub_delay: 0.0,
            speed: 1.0,
            chapters: Vec::new(),
            ab_loop: [None, None],
            error: None,
        }
    }
}

struct MpvHandlePtr(*mut ffi::mpv_handle);
unsafe impl Send for MpvHandlePtr {}
unsafe impl Sync for MpvHandlePtr {}

pub struct Player {
    handle: MpvHandlePtr,
    state: Mutex<PlayerSnapshot>,
    file_loaded: AtomicBool,
    shutting_down: AtomicBool,
    load_gate: PendingLoadGate,
    /// Whether positions are saved; see `resume.rs`.
    resume: AtomicBool,
    /// How often playback (re)started, so a seek can wait for its frame.
    restarts: Mutex<u64>,
    restarted: Condvar,
    /// Subtitles dropped together with a video, added once it has loaded.
    pending_subtitles: Mutex<Vec<PathBuf>>,
}

impl Player {
    pub fn api_version() -> (u32, u32) {
        let v = unsafe { ffi::mpv_client_api_version() };
        (((v >> 16) & 0xffff) as u32, (v & 0xffff) as u32)
    }

    /// Starts mpv. Needs no window, so it can run before there is one; events
    /// queue up until `start_events`.
    pub fn new() -> Result<Arc<Self>, String> {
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
            ("hwdec", HWDEC),
            ("keep-open", "yes"),
            ("idle", "yes"),
            ("input-default-bindings", "no"),
            ("input-vo-keyboard", "no"),
            ("osc", "no"),
            ("osd-level", "0"),
            ("audio-display", "no"),
            // These belong to one file; don't carry them into the next.
            (
                "reset-on-next-file",
                "sub-delay,ab-loop-a,ab-loop-b,loop-file",
            ),
            ("resume-playback", "no"),
            ("terminal", "no"),
            // Frames arrive when they are due, not early: the main thread draws
            // them and must not wait (see BLOCK_FOR_TARGET_TIME in video/macos.rs).
            ("video-timing-offset", "0"),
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
        observe(handle, 11, "track-list", ffi::MPV_FORMAT_STRING);
        observe(handle, 12, "sub-delay", ffi::MPV_FORMAT_DOUBLE);
        observe(handle, 13, "speed", ffi::MPV_FORMAT_DOUBLE);
        observe(handle, 14, "chapter-list", ffi::MPV_FORMAT_STRING);
        // A time, or "no".
        observe(handle, 15, "ab-loop-a", ffi::MPV_FORMAT_STRING);
        observe(handle, 16, "ab-loop-b", ffi::MPV_FORMAT_STRING);

        let player = Arc::new(Self {
            handle: MpvHandlePtr(handle),
            state: Mutex::new(PlayerSnapshot::default()),
            file_loaded: AtomicBool::new(false),
            shutting_down: AtomicBool::new(false),
            load_gate: PendingLoadGate::new(),
            resume: AtomicBool::new(false),
            restarts: Mutex::new(0),
            restarted: Condvar::new(),
            pending_subtitles: Mutex::new(Vec::new()),
        });

        Ok(player)
    }

    pub fn start_events(
        self: &Arc<Self>,
        app: AppHandle,
        timing: Arc<TimingRecorder>,
    ) -> Result<(), String> {
        let player = Arc::clone(self);
        thread::Builder::new()
            .name("mpv-events".into())
            .spawn(move || events::run_event_loop(&player, &app, &timing))
            .map_err(|e| format!("failed to spawn mpv event thread: {e}"))?;
        Ok(())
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
        self.save_position();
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

    pub fn set_speed(&self, speed: f64) -> Result<(), String> {
        let speed = speed.clamp(0.25, 4.0);
        self.command(&["set", "speed", &format!("{speed:.2}")])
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
            self.save_position();
            unsafe {
                ffi::mpv_wakeup(self.handle.0);
            }
        }
    }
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
