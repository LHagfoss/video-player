//! The mini player: a small window that floats in the corner of every space.

use objc2_app_kit::NSWindow;
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::cell::Cell;
use tauri::WebviewWindow;

/// As narrow as the control bar allows; also the window's minimum width.
const WIDTH: f64 = 480.0;
const MARGIN: f64 = 20.0;

thread_local! {
    /// The frame to go back to while the mini player is on. Main thread only.
    static RESTORE: Cell<Option<NSRect>> = const { Cell::new(None) };
}

/// Switches the mini player on or off and says which. Call on the main thread.
pub fn toggle(window: &WebviewWindow) -> Result<bool, String> {
    let text = |e: tauri::Error| e.to_string();
    if window.is_fullscreen().map_err(text)? {
        return Err("Leave fullscreen first".into());
    }
    let ns_window = window.ns_window().map_err(text)?;
    let ns_window = unsafe { &*ns_window.cast::<NSWindow>() };

    let restore = RESTORE.take();
    let on = restore.is_none();
    let target = match restore {
        Some(frame) => frame,
        None => {
            let frame = ns_window.frame();
            let area = ns_window
                .screen()
                .ok_or("The window is not on a screen")?
                .visibleFrame();
            RESTORE.set(Some(frame));
            let height = (WIDTH * frame.size.height / frame.size.width).round();
            NSRect::new(
                NSPoint::new(
                    area.origin.x + area.size.width - WIDTH - MARGIN,
                    area.origin.y + MARGIN,
                ),
                NSSize::new(WIDTH, height),
            )
        }
    };
    window.set_always_on_top(on).map_err(text)?;
    window.set_visible_on_all_workspaces(on).map_err(text)?;
    ns_window.setFrame_display_animate(target, true, true);
    Ok(on)
}
