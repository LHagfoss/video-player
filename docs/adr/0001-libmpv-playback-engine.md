# 0001: libmpv is the playback engine

Status: accepted (2026-12-08)

## Context

We want a clean, IINA-style player that runs well on macOS and Linux, with
Windows later, with a small codebase. The UI is React in a Tauri webview.

Options considered:

- **HTML5 `<video>` in the webview.** Least code, but on Linux it is
  WebKitGTK + GStreamer: patchy MKV/HEVC/AV1 support, no ASS subtitles, weak
  hardware decoding. Not a real player.
- **ffmpeg + our own wgpu renderer.** Full control, but A/V sync, subtitles,
  hardware decoding and colour management are years of work.
- **libmpv.** What IINA, Celluloid and Haruna use. Every format, hardware
  decoding (VA-API, NVDEC, D3D11), ASS subtitles, HDR tone mapping, and a
  property/command API that maps neatly onto a UI.

## Decision

libmpv, driven from Rust. The webview never sees video frames; it sends
commands (`loadfile`, `seek`, `set pause`) and listens to property changes
(`time-pos`, `pause`, `track-list`) over Tauri IPC.

## Consequences

- mpv draws the video through its render API (OpenGL) on a native surface in
  the window, under a transparent webview: a `CAOpenGLLayer` view on macOS
  (as IINA does), a `GtkGLArea` on Linux.
- CSS `backdrop-filter` in the webview cannot see the video pixels, since they
  are not in the webview. Blurred controls over the video ("glass") need the
  native side to blur the video under the rects the UI reports:
  `NSVisualEffectView` on macOS, a GL blur pass on Linux.
- libmpv is a system dependency on Linux (`mpv` package), Homebrew's during
  macOS development (bundled in the `.app` for release), and `libmpv-2.dll`
  on Windows.
