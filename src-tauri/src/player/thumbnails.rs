//! Previews for the seek bar: a second, silent mpv that renders keyframes into
//! memory. It starts on the first hover and goes away when hovering stops.

use super::{check_err, error_string, ffi, set_option};
use std::ffi::{CString, c_int, c_void};
use std::path::PathBuf;
use std::ptr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Retina pixels of the box a preview fits in.
const MAX_WIDTH: f64 = 320.0;
const MAX_HEIGHT: f64 = 240.0;
const TIMEOUT: Duration = Duration::from_millis(1500);
/// How long a frame may trail the event that announces it.
const FRAME_GRACE: Duration = Duration::from_millis(60);

#[derive(Default)]
pub struct Thumbnailer(Mutex<Option<Engine>>);

impl Thumbnailer {
    /// Width and height as little-endian `u16`s, then RGBA pixels. Blocks.
    pub fn frame(&self, path: &str, aspect: f64, seconds: f64) -> Result<Vec<u8>, String> {
        let mut slot = self.0.lock().unwrap();
        if slot.as_ref().is_none_or(|e| e.path.as_os_str() != path) {
            *slot = None;
            *slot = Some(Engine::open(PathBuf::from(path))?);
        }
        let engine = slot.as_ref().ok_or("no preview engine")?;
        engine.frame(seconds, size(aspect))
    }

    pub fn close(&self) {
        *self.0.lock().unwrap() = None;
    }
}

/// Fits the box; the width is a multiple of 16 so rows are 64-byte aligned.
fn size(aspect: f64) -> (usize, usize) {
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect.clamp(0.2, 5.0)
    } else {
        16.0 / 9.0
    };
    let width = MAX_WIDTH.min(MAX_HEIGHT * aspect);
    let width = (width / 16.0).floor().max(1.0) * 16.0;
    (width as usize, (width / aspect).round() as usize)
}

struct Engine {
    path: PathBuf,
    handle: *mut ffi::mpv_handle,
    render: *mut ffi::mpv_render_context,
}

// Only used under the `Thumbnailer` lock.
unsafe impl Send for Engine {}

impl Drop for Engine {
    fn drop(&mut self) {
        unsafe {
            if !self.render.is_null() {
                ffi::mpv_render_context_free(self.render);
            }
            ffi::mpv_terminate_destroy(self.handle);
        }
    }
}

impl Engine {
    fn open(path: PathBuf) -> Result<Self, String> {
        let handle = unsafe { ffi::mpv_create() };
        if handle.is_null() {
            return Err("mpv_create returned null".into());
        }
        // Owns the handle from here, so an early return cleans up.
        let mut engine = Self {
            path,
            handle,
            render: ptr::null_mut(),
        };
        for (key, value) in [
            ("vo", "libmpv"),
            ("hwdec", "no"),
            ("aid", "no"),
            ("sid", "no"),
            ("sub-auto", "no"),
            ("audio-file-auto", "no"),
            ("load-scripts", "no"),
            ("ytdl", "no"),
            ("pause", "yes"),
            ("keep-open", "always"),
            ("osd-level", "0"),
            ("terminal", "no"),
            ("resume-playback", "no"),
            ("hr-seek", "no"),
            ("cache", "no"),
            ("demuxer-readahead-secs", "0"),
            ("demuxer-max-bytes", "4MiB"),
            ("vd-lavc-threads", "2"),
            ("vd-lavc-skiploopfilter", "all"),
            ("vd-lavc-fast", "yes"),
            ("sws-fast", "yes"),
            ("sws-scaler", "fast-bilinear"),
        ] {
            set_option(handle, key, value)?;
        }
        check_err(unsafe { ffi::mpv_initialize(handle) }, "start previews")?;

        let mut params = [
            param(ffi::MPV_RENDER_PARAM_API_TYPE, c"sw".as_ptr()),
            param(ffi::MPV_RENDER_PARAM_INVALID, ptr::null::<c_void>()),
        ];
        let err = unsafe {
            ffi::mpv_render_context_create(&raw mut engine.render, handle, params.as_mut_ptr())
        };
        check_err(err, "render previews")?;

        let path = engine.path.to_string_lossy().into_owned();
        engine.command(&["loadfile", &path])?;
        engine.wait_for(ffi::MPV_EVENT_PLAYBACK_RESTART, |_| {})?;
        Ok(engine)
    }

    fn frame(&self, seconds: f64, (width, height): (usize, usize)) -> Result<Vec<u8>, String> {
        let mut out = vec![0u8; 4 + width * height * 4];
        out[..2].copy_from_slice(&(width as u16).to_le_bytes());
        out[2..4].copy_from_slice(&(height as u16).to_le_bytes());
        let mut pixels = vec![0u8; width * height * 4];

        self.command(&["seek", &format!("{seconds:.3}"), "absolute+keyframes"])?;
        let mut seeking = false;
        let mut drawn = false;
        self.wait_for(ffi::MPV_EVENT_PLAYBACK_RESTART, |event| {
            seeking |= event == ffi::MPV_EVENT_SEEK;
            // mpv waits for someone to show each frame before it goes on.
            if self.has_frame() {
                let _ = self.draw(&mut pixels, width, height);
                drawn |= seeking;
            }
        })?;
        if !drawn {
            let deadline = Instant::now() + FRAME_GRACE;
            while !self.has_frame() && Instant::now() < deadline {
                unsafe { ffi::mpv_wait_event(self.handle, 0.005) };
            }
            self.draw(&mut pixels, width, height)?;
        }

        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        out[4..].copy_from_slice(&pixels);
        Ok(out)
    }

    fn has_frame(&self) -> bool {
        unsafe { ffi::mpv_render_context_update(self.render) & ffi::MPV_RENDER_UPDATE_FRAME != 0 }
    }

    fn draw(&self, pixels: &mut [u8], width: usize, height: usize) -> Result<(), String> {
        let size: [c_int; 2] = [width as c_int, height as c_int];
        let stride: usize = width * 4;
        let wait: c_int = 0;
        let mut params = [
            param(ffi::MPV_RENDER_PARAM_SW_SIZE, size.as_ptr()),
            param(ffi::MPV_RENDER_PARAM_SW_FORMAT, c"rgb0".as_ptr()),
            param(ffi::MPV_RENDER_PARAM_SW_STRIDE, &raw const stride),
            param(ffi::MPV_RENDER_PARAM_SW_POINTER, pixels.as_mut_ptr()),
            param(ffi::MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME, &raw const wait),
            param(ffi::MPV_RENDER_PARAM_INVALID, ptr::null::<c_void>()),
        ];
        let err = unsafe { ffi::mpv_render_context_render(self.render, params.as_mut_ptr()) };
        check_err(err, "draw preview")
    }

    /// Runs `step` with every event until `wanted` comes.
    fn wait_for(&self, wanted: c_int, mut step: impl FnMut(c_int)) -> Result<(), String> {
        let deadline = Instant::now() + TIMEOUT;
        while Instant::now() < deadline {
            let event = unsafe { &*ffi::mpv_wait_event(self.handle, 0.005) };
            step(event.event_id);
            if event.event_id == wanted {
                return Ok(());
            }
            if event.event_id == ffi::MPV_EVENT_END_FILE && !event.data.is_null() {
                let end = unsafe { &*(event.data.cast::<ffi::mpv_event_end_file>()) };
                if end.reason == ffi::MPV_END_FILE_REASON_ERROR {
                    return Err(error_string(end.error));
                }
            }
        }
        Err("the preview took too long".into())
    }

    fn command(&self, args: &[&str]) -> Result<(), String> {
        let args: Vec<CString> = args
            .iter()
            .map(|s| CString::new(*s).map_err(|e| e.to_string()))
            .collect::<Result<_, _>>()?;
        let mut ptrs: Vec<_> = args.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(ptr::null());
        let err = unsafe { ffi::mpv_command_async(self.handle, 0, ptrs.as_ptr()) };
        check_err(err, "preview")
    }
}

fn param<T>(kind: c_int, data: *const T) -> ffi::mpv_render_param {
    ffi::mpv_render_param {
        r#type: kind,
        data: data.cast_mut().cast::<c_void>(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_fit_the_box() {
        assert_eq!(size(16.0 / 9.0), (320, 180));
        let (w, h) = size(9.0 / 16.0);
        assert!(w % 16 == 0 && h <= 240);
        assert_eq!(size(f64::NAN), (320, 180));
    }

    /// `VIDP_TEST_VIDEO=/path cargo test previews_a_real_file -- --ignored --nocapture`
    #[test]
    #[ignore = "needs a video"]
    fn previews_a_real_file() {
        let path = std::env::var("VIDP_TEST_VIDEO").unwrap();
        let thumbs = Thumbnailer::default();
        let mut frames = Vec::new();
        for seconds in [0.0, 5.0, 2.0, 8.0] {
            let start = Instant::now();
            let frame = thumbs.frame(&path, 16.0 / 9.0, seconds).unwrap();
            println!("{seconds}s in {:?}", start.elapsed());
            assert_eq!(frame.len(), 4 + 320 * 180 * 4);
            assert!(
                frame[4..]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|p| p[..3] != [0, 0, 0])
            );
            frames.push(frame);
        }
        assert!(frames[0] != frames[3]);
    }
}
