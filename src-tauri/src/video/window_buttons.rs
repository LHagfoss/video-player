//! The traffic lights, which come and go with the rest of the controls.

use block2::RcBlock;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2_app_kit::{NSAnimationContext, NSButton, NSWindow, NSWindowButton};
use std::cell::Cell;
use tauri::WebviewWindow;

/// Matches the title bar's fade in `src/ui/TopBar.tsx`.
const FADE_SECONDS: f64 = 0.2;

thread_local! {
    static VISIBLE: Cell<bool> = const { Cell::new(true) };
}

fn buttons(window: &NSWindow) -> Vec<Retained<NSButton>> {
    [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ]
    .into_iter()
    .filter_map(|kind| window.standardWindowButton(kind))
    .collect()
}

pub fn set_visible(window: &WebviewWindow, visible: bool) {
    let Ok(ns_window_ptr) = window.ns_window().map(|p| p as usize) else {
        return;
    };
    let _ = window.run_on_main_thread(move || {
        let ns_window = unsafe { &*(ns_window_ptr as *const NSWindow) };
        let buttons = buttons(ns_window);
        let alpha = if visible { 1.0 } else { 0.0 };
        VISIBLE.set(visible);

        // Nothing to see before the window shows, so don't fade on launch.
        if !ns_window.isVisible() {
            for button in &buttons {
                button.setAlphaValue(alpha);
                button.setHidden(!visible);
            }
            return;
        }

        for button in buttons.iter().filter(|_| visible) {
            button.setHidden(false);
        }
        NSAnimationContext::beginGrouping();
        let context = NSAnimationContext::currentContext();
        context.setDuration(FADE_SECONDS);
        for button in &buttons {
            let animator: Retained<NSButton> = unsafe { msg_send![&**button, animator] };
            animator.setAlphaValue(alpha);
        }
        // Invisible buttons still take clicks, unless they came back meanwhile.
        let done = RcBlock::new(move || {
            for button in buttons.iter().filter(|_| !VISIBLE.get()) {
                button.setHidden(true);
            }
        });
        context.setCompletionHandler(Some(&done));
        NSAnimationContext::endGrouping();
    });
}
