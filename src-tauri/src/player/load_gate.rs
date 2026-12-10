use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Buffers `load_file` requests until the native `mpv_render_context` is created.
/// Per libmpv's `render.h`, video initialization fails (leaving audio-only playback)
/// if `loadfile` starts before `mpv_render_context_create()` completes.
pub(super) struct PendingLoadGate {
    inner: Mutex<LoadGateState>,
}

struct LoadGateState {
    ready: bool,
    pending: Option<PathBuf>,
}

impl PendingLoadGate {
    pub(super) fn new() -> Self {
        Self {
            inner: Mutex::new(LoadGateState {
                ready: false,
                pending: None,
            }),
        }
    }

    pub(super) fn request(&self, path: &Path) -> bool {
        let mut g = self.inner.lock().unwrap();
        if g.ready {
            true
        } else {
            g.pending = Some(path.to_path_buf());
            false
        }
    }

    pub(super) fn mark_ready(&self) -> Option<PathBuf> {
        let mut g = self.inner.lock().unwrap();
        g.ready = true;
        g.pending.take()
    }

    pub(super) fn mark_unready(&self) {
        let mut g = self.inner.lock().unwrap();
        g.ready = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_gate_buffers_until_render_ready() {
        let gate = PendingLoadGate::new();
        assert!(!gate.request(Path::new("/tmp/first.mp4")));
        assert!(!gate.request(Path::new("/tmp/second.mp4")));
        assert_eq!(gate.mark_ready(), Some(PathBuf::from("/tmp/second.mp4")));
        assert_eq!(gate.mark_ready(), None);
        assert!(gate.request(Path::new("/tmp/third.mp4")));
    }

    #[test]
    fn load_gate_rebuffers_after_unready() {
        let gate = PendingLoadGate::new();
        assert_eq!(gate.mark_ready(), None);
        assert!(gate.request(Path::new("/tmp/a.mp4")));
        gate.mark_unready();
        assert!(!gate.request(Path::new("/tmp/b.mp4")));
        assert_eq!(gate.mark_ready(), Some(PathBuf::from("/tmp/b.mp4")));
    }
}
