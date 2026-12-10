//! `vidp ctl window-shot`: the whole window, video, blur and controls, as PNG.

use std::path::Path;
use tauri::AppHandle;

#[cfg(target_os = "macos")]
pub fn save(app: &AppHandle, path: &Path) -> Result<(), String> {
    use objc2_app_kit::NSWindow;
    use std::sync::mpsc;
    use std::time::Duration;
    use tauri::Manager;

    let window = app.get_webview_window("main").ok_or("no window")?;
    let (tx, rx) = mpsc::channel();
    let handle = window.clone();
    window
        .run_on_main_thread(move || {
            let number = handle
                .ns_window()
                .map(|w| unsafe { &*w.cast::<NSWindow>() }.windowNumber())
                .ok();
            let _ = tx.send(number);
        })
        .map_err(|e| e.to_string())?;
    let number = rx
        .recv_timeout(Duration::from_secs(5))
        .ok()
        .flatten()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or("the window is not on screen")?;
    macos::capture(number, path)
}

#[cfg(not(target_os = "macos"))]
pub fn save(_app: &AppHandle, _path: &Path) -> Result<(), String> {
    Err("window-shot is not available on this platform yet".into())
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::rc::Retained;
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_foundation::{NSString, NSURL};
    use std::ffi::{c_char, c_void};
    use std::path::Path;
    use std::ptr;

    const INCLUDING_WINDOW: u32 = 1 << 3;
    /// Leaves the window's shadow out.
    const BOUNDS_IGNORE_FRAMING: u32 = 1;
    const RTLD_DEFAULT: *mut c_void = -2_isize as *mut c_void;

    type CreateImage = unsafe extern "C" fn(CGRect, u32, u32, u32) -> *const c_void;

    #[link(name = "ImageIO", kind = "framework")]
    unsafe extern "C" {
        fn CGImageDestinationCreateWithURL(
            url: *const c_void,
            kind: *const c_void,
            count: usize,
            options: *const c_void,
        ) -> *mut c_void;
        fn CGImageDestinationAddImage(
            destination: *mut c_void,
            image: *const c_void,
            properties: *const c_void,
        );
        fn CGImageDestinationFinalize(destination: *mut c_void) -> bool;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(object: *const c_void);
    }

    unsafe extern "C" {
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    /// `CGWindowListCreateImage` is gone from new SDKs but still in the
    /// system. Unlike ScreenCaptureKit it needs no Screen Recording permission
    /// for our own window, so this never prompts.
    pub fn capture(window: u32, path: &Path) -> Result<(), String> {
        let symbol = unsafe { dlsym(RTLD_DEFAULT, c"CGWindowListCreateImage".as_ptr()) };
        if symbol.is_null() {
            return Err("this macOS version has no window capture".into());
        }
        let create = unsafe { std::mem::transmute::<*mut c_void, CreateImage>(symbol) };
        // CGRectNull: just as large as the window.
        let bounds = CGRect::new(
            CGPoint::new(f64::INFINITY, f64::INFINITY),
            CGSize::new(0.0, 0.0),
        );
        let image = unsafe { create(bounds, INCLUDING_WINDOW, window, BOUNDS_IGNORE_FRAMING) };
        if image.is_null() {
            return Err("couldn't capture the window".into());
        }
        let saved = write_png(image, path);
        unsafe { CFRelease(image) };
        if saved {
            Ok(())
        } else {
            Err(format!("couldn't write {}", path.display()))
        }
    }

    fn write_png(image: *const c_void, path: &Path) -> bool {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        let kind = NSString::from_str("public.png");
        unsafe {
            // NSURL and NSString are toll-free bridged to their CF types.
            let destination = CGImageDestinationCreateWithURL(
                Retained::as_ptr(&url).cast(),
                Retained::as_ptr(&kind).cast(),
                1,
                ptr::null(),
            );
            if destination.is_null() {
                return false;
            }
            CGImageDestinationAddImage(destination, image, ptr::null());
            let saved = CGImageDestinationFinalize(destination);
            CFRelease(destination);
            saved
        }
    }
}
