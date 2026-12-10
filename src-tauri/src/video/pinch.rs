//! Trackpad pinch: spread to enter fullscreen, pinch to leave it. WKWebView
//! doesn't pass these events on to JavaScript, so an AppKit monitor reads them.

use crate::haptics::{self, Haptic};
use crate::player::Player;
use crate::settings::SettingsStore;
use block2::RcBlock;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventPhase, NSWindow};
use std::cell::Cell;
use std::ptr::{NonNull, null_mut};
use std::sync::Arc;
use tauri::{Manager, WebviewWindow};

/// How far the fingers must travel before a pinch counts.
const THRESHOLD: f64 = 0.15;

/// Adds up one pinch. `None` once it has fired, until the next one begins.
#[derive(Clone, Copy)]
struct Pinch(Option<f64>);

impl Pinch {
    const START: Self = Self(Some(0.0));

    /// `Some(true)` to enter fullscreen, `Some(false)` to leave it.
    fn add(&mut self, magnification: f64) -> Option<bool> {
        let total = self.0? + magnification;
        let fired = total.abs() >= THRESHOLD;
        self.0 = (!fired).then_some(total);
        fired.then_some(total > 0.0)
    }
}

/// Call on the main thread, once.
pub fn install(window: &WebviewWindow, player: Arc<Player>) -> Result<(), String> {
    let ns_window = window
        .ns_window()
        .map_err(|e| format!("failed to get NSWindow: {e}"))?;
    let number = unsafe { &*ns_window.cast::<NSWindow>() }.windowNumber();
    let window = window.clone();
    let pinch = Cell::new(Pinch::START);

    let handler = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        let e = unsafe { event.as_ref() };
        if e.windowNumber() != number || !player.is_file_loaded() {
            return event.as_ptr();
        }
        let mut current = if e.phase().contains(NSEventPhase::Began) {
            Pinch::START
        } else {
            pinch.get()
        };
        let target = current.add(e.magnification());
        pinch.set(current);
        if let Some(fullscreen) = target
            && window.is_fullscreen().is_ok_and(|now| now != fullscreen)
        {
            if window
                .try_state::<SettingsStore>()
                .is_some_and(|s| s.get().haptics)
            {
                haptics::perform(Haptic::Snap);
            }
            if let Err(e) = window.set_fullscreen(fullscreen) {
                eprintln!("[pinch] {e}");
            }
        }
        null_mut()
    });
    // AppKit keeps the monitor for as long as the app runs.
    unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::Magnify, &handler)
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fires_once_per_pinch() {
        let mut pinch = Pinch::START;
        assert_eq!(pinch.add(0.1), None);
        assert_eq!(pinch.add(0.1), Some(true));
        assert_eq!(pinch.add(0.5), None);
        assert_eq!(pinch.add(-2.0), None);
    }

    #[test]
    fn pinching_in_leaves_fullscreen() {
        let mut pinch = Pinch::START;
        assert_eq!(pinch.add(-0.2), Some(false));
    }

    #[test]
    fn small_wobbles_do_nothing() {
        let mut pinch = Pinch::START;
        assert_eq!(pinch.add(0.1), None);
        assert_eq!(pinch.add(-0.1), None);
    }
}
