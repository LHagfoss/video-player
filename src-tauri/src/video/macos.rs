#![allow(deprecated)]

use crate::player::Player;
use crate::player::ffi;
use crate::timing::TimingRecorder;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameDarkAqua, NSAutoresizingMaskOptions,
    NSColor, NSCursor, NSView, NSWindow, NSWindowButton, NSWindowOrderingMode,
};
use objc2_core_foundation::CFTimeInterval;
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use objc2_quartz_core::{CALayer, CAOpenGLLayer, CATransaction};
use std::cell::Cell;
use std::ffi::{CString, c_char, c_int, c_uint, c_void};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::{AppHandle, WebviewWindow};

type CGLPixelFormatObj = *mut c_void;
type CGLContextObj = *mut c_void;
type CGLPixelFormatAttribute = u32;

const K_CGL_PFA_DOUBLE_BUFFER: CGLPixelFormatAttribute = 5;
const K_CGL_PFA_ACCELERATED: CGLPixelFormatAttribute = 73;
const K_CGL_PFA_ALLOW_OFFLINE_RENDERERS: CGLPixelFormatAttribute = 96;
const K_CGL_PFA_OPEN_GL_PROFILE: CGLPixelFormatAttribute = 99;
const K_CGL_OGLP_VERSION_3_2_CORE: CGLPixelFormatAttribute = 0x3200;

const GL_FRAMEBUFFER_BINDING: c_uint = 0x8CA6;
const GL_COLOR_BUFFER_BIT: c_uint = 0x0000_4000;
const RTLD_LAZY: c_int = 0x1;

unsafe extern "C" {
    fn CGLChoosePixelFormat(
        attribs: *const CGLPixelFormatAttribute,
        pix: *mut CGLPixelFormatObj,
        npix: *mut c_int,
    ) -> c_int;
    fn CGLReleasePixelFormat(pix: CGLPixelFormatObj);
    fn CGLCreateContext(
        pix: CGLPixelFormatObj,
        share: CGLContextObj,
        ctx: *mut CGLContextObj,
    ) -> c_int;
    fn CGLReleaseContext(ctx: CGLContextObj);
    fn CGLSetCurrentContext(ctx: CGLContextObj) -> c_int;

    fn glGetIntegerv(pname: c_uint, params: *mut c_int);
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(mask: c_uint);
    fn glFlush();

    fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;

    static _dispatch_main_q: c_void;
    fn dispatch_async_f(
        queue: *const c_void,
        context: *mut c_void,
        work: unsafe extern "C" fn(*mut c_void),
    );
}

thread_local! {
    static VIDEO_LAYER: Cell<usize> = const { Cell::new(0) };
}

fn gl_framework_handle() -> *mut c_void {
    static HANDLE: OnceLock<usize> = OnceLock::new();
    *HANDLE.get_or_init(|| {
        let path = CString::new("/System/Library/Frameworks/OpenGL.framework/OpenGL").unwrap();
        let h = unsafe { dlopen(path.as_ptr(), RTLD_LAZY) };
        h as usize
    }) as *mut c_void
}

unsafe extern "C" fn gl_get_proc_address(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    if ctx.is_null() || name.is_null() {
        return ptr::null_mut();
    }
    unsafe { dlsym(ctx, name) }
}

struct RenderState {
    player: Arc<Player>,
    timing: Arc<TimingRecorder>,
    app: AppHandle,
    render_ctx: Mutex<usize>,
    layer_ptr: AtomicUsize,
    update_pending: AtomicBool,
    first_frame_marked: AtomicBool,
}

unsafe extern "C" fn main_thread_redraw(ctx: *mut c_void) {
    if ctx.is_null() {
        return;
    }
    let state = unsafe { Arc::from_raw(ctx.cast::<RenderState>()) };
    state.update_pending.store(false, Ordering::Release);
    let ptr = state.layer_ptr.load(Ordering::Acquire);
    if ptr != 0 {
        let layer = unsafe { &*(ptr as *const CALayer) };
        layer.setNeedsDisplay();
    }
}

unsafe extern "C" fn mpv_update_callback(cb_ctx: *mut c_void) {
    if cb_ctx.is_null() {
        return;
    }
    let state_ref = unsafe { &*(cb_ctx.cast::<RenderState>()) };
    if state_ref.layer_ptr.load(Ordering::Acquire) == 0 {
        return;
    }
    if !state_ref.update_pending.swap(true, Ordering::AcqRel) {
        // Bump refcount for the async main-queue task.
        let cloned = unsafe {
            Arc::increment_strong_count(cb_ctx.cast::<RenderState>());
            Arc::from_raw(cb_ctx.cast::<RenderState>())
        };
        let raw = Arc::into_raw(cloned) as *mut c_void;
        unsafe {
            dispatch_async_f(&raw const _dispatch_main_q, raw, main_thread_redraw);
        }
    }
}

struct MpvLayerIvars {
    state: OnceLock<Arc<RenderState>>,
}

define_class!(
    #[unsafe(super(CAOpenGLLayer))]
    #[name = "VpMpvOpenGLLayer"]
    #[ivars = MpvLayerIvars]
    struct MpvOpenGLLayer;

    impl MpvOpenGLLayer {
        #[unsafe(method(copyCGLPixelFormatForDisplayMask:))]
        fn copy_pixel_format(&self, _mask: u32) -> CGLPixelFormatObj {
            let attribs_primary = [
                K_CGL_PFA_OPEN_GL_PROFILE,
                K_CGL_OGLP_VERSION_3_2_CORE,
                K_CGL_PFA_ACCELERATED,
                K_CGL_PFA_DOUBLE_BUFFER,
                K_CGL_PFA_ALLOW_OFFLINE_RENDERERS,
                0,
            ];
            let mut pix: CGLPixelFormatObj = ptr::null_mut();
            let mut npix: c_int = 0;
            let err = unsafe { CGLChoosePixelFormat(attribs_primary.as_ptr(), &raw mut pix, &raw mut npix) };
            if err != 0 || pix.is_null() {
                let attribs_fallback = [
                    K_CGL_PFA_OPEN_GL_PROFILE,
                    K_CGL_OGLP_VERSION_3_2_CORE,
                    K_CGL_PFA_DOUBLE_BUFFER,
                    0,
                ];
                unsafe {
                    CGLChoosePixelFormat(attribs_fallback.as_ptr(), &raw mut pix, &raw mut npix);
                }
            }
            pix
        }

        #[unsafe(method(releaseCGLPixelFormat:))]
        fn release_pixel_format(&self, pf: CGLPixelFormatObj) {
            if !pf.is_null() {
                unsafe { CGLReleasePixelFormat(pf) };
            }
        }

        #[unsafe(method(copyCGLContextForPixelFormat:))]
        fn copy_context(&self, pf: CGLPixelFormatObj) -> CGLContextObj {
            let mut ctx: CGLContextObj = ptr::null_mut();
            let err = unsafe { CGLCreateContext(pf, ptr::null_mut(), &raw mut ctx) };
            if err != 0 || ctx.is_null() {
                eprintln!("[video] CGLCreateContext failed: {err}");
                return ptr::null_mut();
            }

            if let Some(state) = self.ivars().state.get() {
                unsafe {
                    CGLSetCurrentContext(ctx);
                }
                let mut gl_init = ffi::mpv_opengl_init_params {
                    get_proc_address: Some(gl_get_proc_address),
                    get_proc_address_ctx: gl_framework_handle(),
                };
                let api_type = c"opengl";
                let mut params = [
                    ffi::mpv_render_param {
                        r#type: ffi::MPV_RENDER_PARAM_API_TYPE,
                        data: api_type.as_ptr() as *mut c_void,
                    },
                    ffi::mpv_render_param {
                        r#type: ffi::MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
                        data: (&raw mut gl_init).cast::<c_void>(),
                    },
                    ffi::mpv_render_param {
                        r#type: ffi::MPV_RENDER_PARAM_INVALID,
                        data: ptr::null_mut(),
                    },
                ];

                let mut render_ctx: *mut ffi::mpv_render_context = ptr::null_mut();
                let rc_err = unsafe {
                    ffi::mpv_render_context_create(
                        &raw mut render_ctx,
                        state.player.raw_handle(),
                        params.as_mut_ptr(),
                    )
                };
                let mut created = false;
                if rc_err < 0 || render_ctx.is_null() {
                    eprintln!("[video] mpv_render_context_create failed: {rc_err}");
                } else {
                    *state.render_ctx.lock().unwrap() = render_ctx as usize;
                    let raw_state = Arc::as_ptr(state) as *mut c_void;
                    unsafe {
                        ffi::mpv_render_context_set_update_callback(
                            render_ctx,
                            Some(mpv_update_callback),
                            raw_state,
                        );
                    }
                    created = true;
                }
                unsafe {
                    CGLSetCurrentContext(ptr::null_mut());
                }
                if created {
                    state.player.mark_render_ready();
                }
            }

            ctx
        }

        #[unsafe(method(releaseCGLContext:))]
        fn release_context(&self, ctx: CGLContextObj) {
            if let Some(state) = self.ivars().state.get() {
                let prev_layer = state.layer_ptr.swap(0, Ordering::AcqRel);
                if prev_layer != 0 {
                    VIDEO_LAYER.with(|slot| {
                        if slot.get() == prev_layer {
                            slot.set(0);
                        }
                    });
                }
                state.player.mark_render_unready();
                let rc_ptr = {
                    let mut guard = state.render_ctx.lock().unwrap();
                    let ptr = *guard;
                    *guard = 0;
                    ptr
                };
                if rc_ptr != 0 {
                    unsafe {
                        CGLSetCurrentContext(ctx);
                        let rc = rc_ptr as *mut ffi::mpv_render_context;
                        ffi::mpv_render_context_set_update_callback(rc, None, ptr::null_mut());
                        ffi::mpv_render_context_free(rc);
                        CGLSetCurrentContext(ptr::null_mut());
                    }
                }
            }
            if !ctx.is_null() {
                unsafe { CGLReleaseContext(ctx) };
            }
        }

        #[unsafe(method(canDrawInCGLContext:pixelFormat:forLayerTime:displayTime:))]
        fn can_draw(
            &self,
            _ctx: CGLContextObj,
            _pf: CGLPixelFormatObj,
            _t: CFTimeInterval,
            _ts: *const c_void,
        ) -> bool {
            self.ivars()
                .state
                .get()
                .is_some_and(|s| *s.render_ctx.lock().unwrap() != 0)
        }

        #[unsafe(method(drawInCGLContext:pixelFormat:forLayerTime:displayTime:))]
        fn draw(
            &self,
            _ctx: CGLContextObj,
            _pf: CGLPixelFormatObj,
            _t: CFTimeInterval,
            _ts: *const c_void,
        ) {
            let Some(state) = self.ivars().state.get() else {
                unsafe {
                    glClearColor(0.0, 0.0, 0.0, 1.0);
                    glClear(GL_COLOR_BUFFER_BIT);
                    glFlush();
                }
                return;
            };

            let rc_ptr = *state.render_ctx.lock().unwrap();
            if rc_ptr == 0 {
                unsafe {
                    glClearColor(0.0, 0.0, 0.0, 1.0);
                    glClear(GL_COLOR_BUFFER_BIT);
                    glFlush();
                }
                return;
            }

            let rc = rc_ptr as *mut ffi::mpv_render_context;
            let _flags = unsafe { ffi::mpv_render_context_update(rc) };

            let mut fbo: c_int = 0;
            unsafe { glGetIntegerv(GL_FRAMEBUFFER_BINDING, &raw mut fbo) };

            let bounds = self.bounds();
            let scale = self.contentsScale();
            let w = (bounds.size.width * scale).round().max(1.0) as c_int;
            let h = (bounds.size.height * scale).round().max(1.0) as c_int;

            let mut mpv_fbo = ffi::mpv_opengl_fbo {
                fbo,
                w,
                h,
                internal_format: 0,
            };
            let mut flip_y: c_int = 1;
            // Waiting for the frame's time here would hold up every click and
            // gesture: this runs on the main thread.
            let mut block: c_int = 0;
            let mut params = [
                ffi::mpv_render_param {
                    r#type: ffi::MPV_RENDER_PARAM_OPENGL_FBO,
                    data: (&raw mut mpv_fbo).cast::<c_void>(),
                },
                ffi::mpv_render_param {
                    r#type: ffi::MPV_RENDER_PARAM_FLIP_Y,
                    data: (&raw mut flip_y).cast::<c_void>(),
                },
                ffi::mpv_render_param {
                    r#type: ffi::MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME,
                    data: (&raw mut block).cast::<c_void>(),
                },
                ffi::mpv_render_param {
                    r#type: ffi::MPV_RENDER_PARAM_INVALID,
                    data: ptr::null_mut(),
                },
            ];

            let render_err = unsafe {
                let r = ffi::mpv_render_context_render(rc, params.as_mut_ptr());
                glFlush();
                ffi::mpv_render_context_report_swap(rc);
                r
            };

            if state.player.is_file_loaded()
                && !state.first_frame_marked.swap(true, Ordering::SeqCst)
            {
                eprintln!("[video] first_frame rendered: err={render_err} fbo={fbo} size={w}x{h} scale={scale}");
                if state.timing.mark_first_frame() {
                    state.app.exit(0);
                }
            }
        }
    }
);

impl MpvOpenGLLayer {
    fn new_with_state(state: Arc<RenderState>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(MpvLayerIvars {
            state: OnceLock::new(),
        });
        let layer: Retained<Self> = unsafe { msg_send![super(this), init] };
        let _ = layer.ivars().state.set(state);
        layer
    }
}

pub fn attach_video_surface(
    window: &WebviewWindow,
    player: Arc<Player>,
    timing: Arc<TimingRecorder>,
    app: AppHandle,
) -> Result<(), String> {
    let ns_window_ptr = window
        .ns_window()
        .map_err(|e| format!("failed to get NSWindow: {e}"))? as usize;

    let state = Arc::new(RenderState {
        player,
        timing,
        app,
        render_ctx: Mutex::new(0),
        layer_ptr: AtomicUsize::new(0),
        update_pending: AtomicBool::new(false),
        first_frame_marked: AtomicBool::new(false),
    });

    let attach = move |mtm: MainThreadMarker| {
        let ns_window = unsafe { &*(ns_window_ptr as *const NSWindow) };

        // Force dark Aqua appearance so native traffic lights and NSVisualEffectView
        // always use the dark frosted glass palette.
        if let Some(dark) = unsafe { NSAppearance::appearanceNamed(NSAppearanceNameDarkAqua) } {
            ns_window.setAppearance(Some(&dark));
        }
        ns_window.setBackgroundColor(Some(&NSColor::blackColor()));
        ns_window.setOpaque(true);

        let Some(content_view) = ns_window.contentView() else {
            eprintln!("[video] NSWindow has no contentView");
            return;
        };

        let bounds = content_view.bounds();
        let scale = ns_window.backingScaleFactor();

        let layer = MpvOpenGLLayer::new_with_state(Arc::clone(&state));
        layer.setAsynchronous(false);
        layer.setContentsScale(scale);
        layer.setNeedsDisplayOnBoundsChange(true);
        layer.setFrame(bounds);

        let layer_raw: *const MpvOpenGLLayer = Retained::as_ptr(&layer);
        state.layer_ptr.store(layer_raw as usize, Ordering::Release);
        VIDEO_LAYER.with(|slot| slot.set(layer_raw as usize));

        let video_view = NSView::initWithFrame(
            mtm.alloc::<NSView>(),
            NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(bounds.size.width, bounds.size.height),
            ),
        );
        video_view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        // Layer-hosting NSView: setLayer BEFORE setWantsLayer(true).
        video_view.setLayer(Some(&layer));
        video_view.setWantsLayer(true);

        // Insert below the first existing subview (the WKWebView).
        let subviews = content_view.subviews();
        if let Some(first_subview) = subviews.firstObject() {
            content_view.addSubview_positioned_relativeTo(
                &video_view,
                NSWindowOrderingMode::Below,
                Some(&first_subview),
            );
        } else {
            content_view.addSubview(&video_view);
        }

        // Ensure WKWebView is transparent so our native video + glass show through.
        for subview in subviews.iter() {
            if let Some(sub_layer) = subview.layer() {
                sub_layer.setOpaque(false);
                sub_layer.setBackgroundColor(None);
            }
            let obj: &AnyObject = &subview;
            let responds: bool =
                unsafe { msg_send![obj, respondsToSelector: objc2::sel!(_setDrawsBackground:)] };
            if responds {
                let _: () = unsafe { msg_send![obj, _setDrawsBackground: false] };
            }
        }

        // Trigger an initial draw so CGL context + mpv_render_context initialize immediately.
        layer.setNeedsDisplay();
    };

    if let Some(mtm) = MainThreadMarker::new() {
        attach(mtm);
    } else {
        window
            .run_on_main_thread(move || {
                let mtm = MainThreadMarker::new().expect("must run on main thread");
                attach(mtm);
            })
            .map_err(|e| format!("run_on_main_thread failed: {e}"))?;
    }

    Ok(())
}

pub fn request_redraw(window: &WebviewWindow) {
    let redraw = || {
        let ptr = VIDEO_LAYER.with(Cell::get);
        if ptr != 0 {
            let layer = unsafe { &*(ptr as *const CALayer) };
            layer.setNeedsDisplay();
        }
    };
    if MainThreadMarker::new().is_some() {
        redraw();
    } else {
        let _ = window.run_on_main_thread(redraw);
    }
}

pub fn set_chrome_visible(window: &WebviewWindow, visible: bool) {
    let Ok(ns_window_ptr) = window.ns_window().map(|p| p as usize) else {
        return;
    };
    let _ = window.run_on_main_thread(move || {
        let ns_window = unsafe { &*(ns_window_ptr as *const NSWindow) };
        let alpha = if visible { 1.0_f64 } else { 0.0_f64 };
        CATransaction::begin();
        for kind in [
            NSWindowButton::CloseButton,
            NSWindowButton::MiniaturizeButton,
            NSWindowButton::ZoomButton,
        ] {
            if let Some(btn) = ns_window.standardWindowButton(kind) {
                btn.setAlphaValue(alpha);
                btn.setHidden(!visible);
            }
        }
        CATransaction::commit();
    });
}

pub fn set_cursor_visible(window: &WebviewWindow, visible: bool) {
    let Ok(ns_window_ptr) = window.ns_window().map(|p| p as usize) else {
        return;
    };
    let _ = window.run_on_main_thread(move || {
        if visible {
            NSCursor::setHiddenUntilMouseMoves(false);
            return;
        }
        let ns_window = unsafe { &*(ns_window_ptr as *const NSWindow) };
        if !ns_window.isKeyWindow() {
            return;
        }
        let Some(content_view) = ns_window.contentView() else {
            return;
        };
        let bounds = content_view.bounds();
        let pt = ns_window.mouseLocationOutsideOfEventStream();
        let inside =
            pt.x >= 0.0 && pt.x <= bounds.size.width && pt.y >= 0.0 && pt.y <= bounds.size.height;
        if inside {
            NSCursor::setHiddenUntilMouseMoves(true);
        }
    });
}

/// Lock the macOS window's content aspect ratio natively via AppKit, and optionally
/// snap the window size to match (clamped to 85% of the current monitor, skipped in fullscreen).
/// Passing `width <= 0.0 || height <= 0.0` unlocks free resizing.
pub fn set_window_aspect_ratio(window: &WebviewWindow, width: f64, height: f64, resize: bool) {
    let Ok(ns_window_ptr) = window.ns_window().map(|p| p as usize) else {
        return;
    };
    let is_fullscreen = window.is_fullscreen().unwrap_or(false);
    let max_bounds = window.current_monitor().ok().flatten().map(|m| {
        let scale = m.scale_factor();
        let sz = m.size();
        (
            (sz.width as f64 / scale) * 0.85,
            (sz.height as f64 / scale) * 0.85,
        )
    });

    let _ = window.run_on_main_thread(move || {
        let ns_window = unsafe { &*(ns_window_ptr as *const NSWindow) };
        if width <= 0.0 || height <= 0.0 {
            ns_window.setResizeIncrements(NSSize::new(1.0, 1.0));
            return;
        }

        ns_window.setContentAspectRatio(NSSize::new(width, height));

        if resize && !is_fullscreen {
            let ratio = width / height;
            let current_w = ns_window
                .contentView()
                .map(|v| v.bounds().size.width)
                .unwrap_or(1280.0);
            let (max_w, max_h) = max_bounds.unwrap_or((1440.0, 900.0));

            let mut target_w = current_w.clamp(480.0, max_w.max(480.0));
            let mut target_h = target_w / ratio;
            if target_h > max_h {
                target_h = max_h.max(270.0);
                target_w = target_h * ratio;
            }
            if target_h < 270.0 {
                target_h = 270.0;
                target_w = (target_h * ratio).min(max_w.max(480.0));
            }
            ns_window.setContentSize(NSSize::new(target_w.round(), target_h.round()));
        }
    });
}
