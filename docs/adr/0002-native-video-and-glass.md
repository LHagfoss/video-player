# 0002: Native video surface and glass blur layer

Status: accepted (2026-12-08)

## Context

`video-player` renders video with `libmpv` (ADR 0001) and draws chrome (top bar,
floating OSC, HUD pills, menus) in a Tauri 2 webview. Two constraints shape how
video and blurred glass are layered:

1. **Video must never pass through JavaScript or the webview.** Reading frames
   back to CPU/JS adds latency, burns power on 4K HEVC 10-bit, and delays the
   first frame until the webview boots.
2. **CSS `backdrop-filter` cannot blur the video.** Because the video surface is
   a native view behind the transparent webview, neither WKWebView nor WebKitGTK
   exposes the video surface's pixels to CSS `backdrop-filter`.

## Decision

The window's native view hierarchy has three layers, bottom to top:

```text
NSWindow.contentView (macOS)
 ├─ 1. Video view        NSView hosting a CAOpenGLLayer (mpv render API)
 ├─ 2. Glass container   NSView holding NSVisualEffectView (.withinWindow) per rect
 └─ 3. Webview           WKWebView with drawsBackground = NO (tint, borders, icons, text)
```

### Video surface (`src-tauri/src/video/macos.rs`)

- A layer-hosting `NSView` backs a custom `CAOpenGLLayer` subclass
  (`VpMpvOpenGLLayer`) with `asynchronous = NO` so paused playback consumes
  ~0% CPU.
- `copyCGLPixelFormatForDisplayMask:` requests OpenGL 3.2 Core, accelerated,
  double-buffered.
- `copyCGLContextForPixelFormat:` creates the `CGLContextObj` and initializes
  `mpv_render_context` with `MPV_RENDER_API_TYPE_OPENGL`, resolving GL symbols
  via `dlopen("/System/Library/Frameworks/OpenGL.framework/OpenGL")` + `dlsym`.
- mpv's render update callback coalesces redraws with an `AtomicBool` and
  dispatches `setNeedsDisplay` to the main queue.
- `drawInCGLContext:` queries `GL_FRAMEBUFFER_BINDING`, passes pixel dimensions
  (`bounds * contentsScale`) and `MPV_RENDER_PARAM_FLIP_Y = 1` to
  `mpv_render_context_render`, calls `glFlush`, and reports swap via
  `mpv_render_context_report_swap`.
- `libmpv` is linked directly via a thin hand-written FFI (`player/ffi.rs`)
  rather than `libmpv2` + `bindgen`, keeping zero extra build dependencies and
  clean compatibility with Homebrew mpv 0.42 (libmpv 2.6.0).

### Native glass (`src-tauri/src/glass/macos.rs`)

- React `<Glass>` components measure their bounding box (`ResizeObserver` +
  `getBoundingClientRect`), corner radius, and animated opacity, and report the
  active list in one batched IPC call (`set_glass_rects`) per frame.
- Rust maintains one `NSVisualEffectView` per active rect ID inside the glass
  container (`blendingMode = WithinWindow`, `material = HUDWindow`,
  `state = Active`, `layer.cornerRadius = radius`, `layer.masksToBounds = YES`).
- Coordinate conversion flips CSS top-left Y to AppKit bottom-left Y
  (`ns_y = container_height - y - height`) inside a `CATransaction` with
  `disableActions = YES` so native blur tracks UI movement with zero lag.
- The webview paints only the translucent dark tint, subtle 1 px inner highlight,
  and foreground controls — never `backdrop-filter`.

## Consequences

- Real macOS compositor blur over 4K hardware-decoded video at full frame rate,
  matching IINA's architecture.
- First video frame renders as soon as `mpv` decodes it, without waiting for
  React to mount.
- Linux (M4) will implement the same `video/` and `glass/` module boundary using
  `GtkGLArea` + a dual-Kawase GL blur pass clipped to the same reported rects.
