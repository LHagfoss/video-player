//! Waiting access to mpv: property reads and commands that report their
//! result. Keep these off the main thread, which mpv needs for rendering.

use super::{Player, check_err, ffi};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;
use std::time::Duration;

const SEEK_WAIT: Duration = Duration::from_secs(3);

impl Player {
    fn get<T: Default>(&self, name: &str, format: c_int) -> Option<T> {
        let name = CString::new(name).ok()?;
        let mut value = T::default();
        let err = unsafe {
            ffi::mpv_get_property(
                self.handle.0,
                name.as_ptr(),
                format,
                (&raw mut value).cast::<c_void>(),
            )
        };
        (err >= 0).then_some(value)
    }

    pub fn get_f64(&self, name: &str) -> Option<f64> {
        self.get::<f64>(name, ffi::MPV_FORMAT_DOUBLE)
    }

    pub fn get_flag(&self, name: &str) -> Option<bool> {
        self.get::<c_int>(name, ffi::MPV_FORMAT_FLAG)
            .map(|v| v != 0)
    }

    pub fn get_string(&self, name: &str) -> Option<String> {
        read_string(self.handle.0, name)
    }

    pub fn set_string(&self, name: &str, value: &str) -> Result<(), String> {
        let c_name = CString::new(name).map_err(|e| e.to_string())?;
        let c_value = CString::new(value).map_err(|e| e.to_string())?;
        let err = unsafe {
            ffi::mpv_set_property_string(self.handle.0, c_name.as_ptr(), c_value.as_ptr())
        };
        check_err(err, &format!("set {name}"))
    }

    /// Runs a command and waits for mpv to say whether it worked.
    pub fn command_sync(&self, args: &[&str]) -> Result<(), String> {
        let c_args: Vec<CString> = args
            .iter()
            .map(|s| CString::new(*s).map_err(|e| e.to_string()))
            .collect::<Result<_, _>>()?;
        let mut ptrs: Vec<*const c_char> = c_args.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(ptr::null());
        let err = unsafe { ffi::mpv_command(self.handle.0, ptrs.as_ptr()) };
        check_err(err, args.first().copied().unwrap_or("command"))
    }

    /// Seeks and waits until the new frame plays, so whoever asked can look at
    /// it. `flags` are mpv's. A slow seek just goes on after the wait.
    pub fn seek_and_wait(&self, amount: f64, flags: &str) -> Result<(), String> {
        let before = *self.restarts.lock().unwrap();
        self.command_sync(&["seek", &format!("{amount:.3}"), flags])?;
        let restarts = self.restarts.lock().unwrap();
        let _ = self
            .restarted
            .wait_timeout_while(restarts, SEEK_WAIT, |now| *now == before);
        Ok(())
    }

    /// mpv's own version string, without starting playback.
    pub fn mpv_version() -> Option<String> {
        let handle = unsafe { ffi::mpv_create() };
        if handle.is_null() {
            return None;
        }
        let version = unsafe {
            (ffi::mpv_initialize(handle) >= 0)
                .then(|| read_string(handle, "mpv-version"))
                .flatten()
        };
        unsafe { ffi::mpv_terminate_destroy(handle) };
        version
    }
}

fn read_string(handle: *mut ffi::mpv_handle, name: &str) -> Option<String> {
    let name = CString::new(name).ok()?;
    let ptr = unsafe { ffi::mpv_get_property_string(handle, name.as_ptr()) };
    if ptr.is_null() {
        return None;
    }
    let value = unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned();
    unsafe { ffi::mpv_free(ptr.cast::<c_void>()) };
    Some(value)
}
