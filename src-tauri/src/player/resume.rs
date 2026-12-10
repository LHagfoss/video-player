//! Picks a video up where it was left. mpv keeps the positions as hashed files
//! in our data dir, never next to the video.

use super::Player;
use std::path::Path;
use std::sync::atomic::Ordering;

/// Shorter videos start over.
const MIN_DURATION: f64 = 60.0;

/// Barely started and nearly finished videos start over too.
fn worth_saving(time_pos: f64, duration: f64) -> bool {
    duration >= MIN_DURATION && time_pos > 10.0 && time_pos < duration * 0.95
}

impl Player {
    /// Off until called, so `bench` neither resumes nor saves.
    pub fn enable_resume(&self, dir: &Path) -> Result<(), String> {
        self.set_string("watch-later-options", "start")?;
        self.set_string("watch-later-dir", &dir.to_string_lossy())?;
        self.set_string("resume-playback", "yes")?;
        self.resume.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// Remembers how far the open video got. Call before it closes.
    pub(super) fn save_position(&self) {
        if !self.resume.load(Ordering::SeqCst) || !self.is_file_loaded() {
            return;
        }
        let snap = self.snapshot();
        let command = if worth_saving(snap.time_pos, snap.duration) {
            "write-watch-later-config"
        } else {
            "delete-watch-later-config"
        };
        if let Err(e) = self.command_sync(&[command]) {
            eprintln!("[resume] {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::worth_saving;

    #[test]
    fn saves_only_the_middle_of_long_videos() {
        assert!(worth_saving(300.0, 1200.0));
        assert!(!worth_saving(5.0, 1200.0));
        assert!(!worth_saving(1190.0, 1200.0));
        assert!(!worth_saving(30.0, 50.0));
    }
}
