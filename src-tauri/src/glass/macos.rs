use super::GlassRect;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial,
    NSVisualEffectState, NSVisualEffectView, NSWindow, NSWindowOrderingMode,
};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use objc2_quartz_core::CATransaction;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use tauri::WebviewWindow;

struct GlassState {
    container: Retained<NSView>,
    views: HashMap<String, Retained<NSVisualEffectView>>,
}

thread_local! {
    static GLASS_STATE: RefCell<Option<GlassState>> = const { RefCell::new(None) };
}

pub fn init_glass_layer(window: &WebviewWindow) -> Result<(), String> {
    let ns_window_ptr = window
        .ns_window()
        .map_err(|e| format!("failed to get NSWindow: {e}"))? as usize;

    let init = move |mtm: MainThreadMarker| {
        let ns_window = unsafe { &*(ns_window_ptr as *const NSWindow) };
        let Some(content_view) = ns_window.contentView() else {
            return;
        };

        let bounds = content_view.bounds();
        let container = NSView::initWithFrame(
            mtm.alloc::<NSView>(),
            NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(bounds.size.width, bounds.size.height),
            ),
        );
        container.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );

        // Place the glass container directly below the topmost subview (WKWebView),
        // which puts it ABOVE the MpvVideoView!
        let subviews = content_view.subviews();
        if let Some(webview) = subviews.lastObject() {
            content_view.addSubview_positioned_relativeTo(
                &container,
                NSWindowOrderingMode::Below,
                Some(&webview),
            );
        } else {
            content_view.addSubview(&container);
        }

        GLASS_STATE.with(|slot| {
            *slot.borrow_mut() = Some(GlassState {
                container,
                views: HashMap::new(),
            });
        });
    };

    if let Some(mtm) = MainThreadMarker::new() {
        init(mtm);
    } else {
        window
            .run_on_main_thread(move || {
                let mtm = MainThreadMarker::new().expect("must run on main thread");
                init(mtm);
            })
            .map_err(|e| format!("run_on_main_thread failed: {e}"))?;
    }

    Ok(())
}

pub fn set_glass_rects(window: &WebviewWindow, rects: Vec<GlassRect>) {
    let _ = window.run_on_main_thread(move || {
        let mtm = MainThreadMarker::new().expect("must run on main thread");
        GLASS_STATE.with(|slot| {
            let mut borrow = slot.borrow_mut();
            let Some(state) = borrow.as_mut() else {
                return;
            };

            let container_bounds = state.container.bounds();
            let container_w = container_bounds.size.width;
            let container_h = container_bounds.size.height;
            let active_ids: HashSet<&str> = rects.iter().map(|r| r.id.as_str()).collect();

            CATransaction::begin();
            CATransaction::setDisableActions(true);

            // Remove stale views.
            state.views.retain(|id, view| {
                if active_ids.contains(id.as_str()) {
                    true
                } else {
                    view.removeFromSuperview();
                    false
                }
            });

            // Create or update active views.
            for rect in &rects {
                let view = state.views.entry(rect.id.clone()).or_insert_with(|| {
                    let v = NSVisualEffectView::initWithFrame(
                        mtm.alloc::<NSVisualEffectView>(),
                        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1.0, 1.0)),
                    );
                    v.setBlendingMode(NSVisualEffectBlendingMode::WithinWindow);
                    v.setMaterial(NSVisualEffectMaterial::HUDWindow);
                    v.setState(NSVisualEffectState::Active);
                    v.setWantsLayer(true);
                    let mask = match rect.id.as_str() {
                        // Keeps its distance to the horizontal center and the bottom
                        // (AppKit non-flipped Y). The tracks menu hangs on the OSC.
                        "osc" | "tracks" => {
                            NSAutoresizingMaskOptions::ViewMinXMargin
                                | NSAutoresizingMaskOptions::ViewMaxXMargin
                                | NSAutoresizingMaskOptions::ViewMaxYMargin
                        }
                        // Anchored to top-left (AppKit non-flipped Y).
                        "hud" => {
                            NSAutoresizingMaskOptions::ViewMaxXMargin
                                | NSAutoresizingMaskOptions::ViewMinYMargin
                        }
                        // Stays in the middle.
                        "settings" => {
                            NSAutoresizingMaskOptions::ViewMinXMargin
                                | NSAutoresizingMaskOptions::ViewMaxXMargin
                                | NSAutoresizingMaskOptions::ViewMinYMargin
                                | NSAutoresizingMaskOptions::ViewMaxYMargin
                        }
                        _ => NSAutoresizingMaskOptions::ViewNotSizable,
                    };
                    v.setAutoresizingMask(mask);
                    state.container.addSubview(&v);
                    v
                });

                if rect.width <= 0.5 || rect.height <= 0.5 || rect.opacity <= 0.001 {
                    view.setHidden(true);
                    continue;
                }

                // Compute native frame anchored to the live container size so async WKWebView
                // layout updates never fight NSAutoresizingMask during window resize.
                let or = |v: f64, fallback: f64| if v > 0.5 { v } else { fallback };
                let ref_w = or(rect.viewport_w, container_w);
                let ref_h = or(rect.viewport_h, container_h);
                let (ns_x, ns_y) = match rect.id.as_str() {
                    "settings" => (
                        rect.x + (container_w - ref_w) * 0.5,
                        ref_h - rect.y - rect.height + (container_h - ref_h) * 0.5,
                    ),
                    "osc" | "tracks" => {
                        let bottom_inset = (ref_h - rect.y - rect.height).max(0.0);
                        (rect.x + (container_w - ref_w) * 0.5, bottom_inset)
                    }
                    _ => (rect.x, container_h - rect.y - rect.height),
                };
                view.setFrame(NSRect::new(
                    NSPoint::new(ns_x, ns_y),
                    NSSize::new(rect.width, rect.height),
                ));
                view.setAlphaValue(rect.opacity.clamp(0.0, 1.0));
                view.setHidden(false);

                if let Some(layer) = view.layer() {
                    layer.setCornerRadius(rect.radius.max(0.0));
                    layer.setMasksToBounds(true);
                }
            }

            CATransaction::commit();
        });
    });
}
