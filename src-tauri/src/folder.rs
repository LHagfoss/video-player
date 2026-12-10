//! The other videos in the folder of the one that is open.

use crate::open_panel::VIDEO_EXTENSIONS;
use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};

/// The video `step` places after `path` in its folder, in natural order.
pub fn neighbour(path: &Path, step: isize) -> Result<Option<PathBuf>, String> {
    let dir = path.parent().ok_or("This video is not in a folder")?;
    let mut videos: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("Can't read the folder: {e}"))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|p| p == path || is_video(p))
        .collect();
    videos.sort_by(|a, b| natural(&name(a), &name(b)));
    let here = videos.iter().position(|p| p == path);
    Ok(here
        .and_then(|i| i.checked_add_signed(step))
        .and_then(|i| videos.get(i).cloned()))
}

fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}

fn is_video(path: &Path) -> bool {
    // macOS leaves "._name.mp4" files on foreign disks.
    !name(path).starts_with('.')
        && path.extension().is_some_and(|ext| {
            VIDEO_EXTENSIONS.contains(&ext.to_string_lossy().to_lowercase().as_str())
        })
}

/// Orders "episode 2" before "episode 10".
fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let (da, db) = (digits(a), digits(b));
        if da > 0 && db > 0 {
            let (na, nb) = (
                a[..da].trim_start_matches('0'),
                b[..db].trim_start_matches('0'),
            );
            let order = na.len().cmp(&nb.len()).then_with(|| na.cmp(nb));
            if order.is_ne() {
                return order;
            }
            (a, b) = (&a[da..], &b[db..]);
            continue;
        }
        let (mut ca, mut cb) = (a.chars(), b.chars());
        match (ca.next(), cb.next()) {
            (Some(x), Some(y)) if x == y => (a, b) = (ca.as_str(), cb.as_str()),
            (x, y) => return x.cmp(&y),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_sort_by_value() {
        let mut names = ["e10", "e2", "e1b", "e1", "e02x"];
        names.sort_by(|a, b| natural(a, b));
        assert_eq!(names, ["e1", "e1b", "e2", "e02x", "e10"]);
    }

    #[test]
    fn steps_through_the_videos_only() {
        let dir = std::env::temp_dir().join(format!("vidp-folder-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for file in ["e10.mkv", "e2.MP4", "notes.txt", "._e3.mkv"] {
            fs::write(dir.join(file), "").unwrap();
        }
        let at = |file: &str, step| neighbour(&dir.join(file), step).unwrap();
        assert_eq!(at("e2.MP4", 1), Some(dir.join("e10.mkv")));
        assert_eq!(at("e10.mkv", 1), None);
        assert_eq!(at("e2.MP4", -1), None);
        fs::remove_dir_all(&dir).unwrap();
    }
}
