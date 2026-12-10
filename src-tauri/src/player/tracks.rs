//! Audio and subtitle tracks: listing, picking and adding external files.

use super::Player;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    Audio,
    Sub,
}

impl TrackKind {
    /// The mpv property that selects a track of this kind.
    fn property(self) -> &'static str {
        match self {
            Self::Audio => "aid",
            Self::Sub => "sid",
        }
    }
}

/// Mirrored in `src/ipc/player.ts`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Track {
    pub kind: TrackKind,
    /// Unique within its kind; what `set_track` takes.
    pub id: i64,
    pub title: Option<String>,
    pub lang: Option<String>,
    pub codec: Option<String>,
    /// Audio channel count.
    pub channels: Option<i64>,
    pub selected: bool,
    pub forced: bool,
    pub external: bool,
}

/// The part of an mpv `track-list` entry we read.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct MpvTrack {
    id: i64,
    #[serde(rename = "type")]
    kind: String,
    title: Option<String>,
    lang: Option<String>,
    codec: Option<String>,
    demux_channel_count: Option<i64>,
    #[serde(default)]
    selected: bool,
    #[serde(default)]
    forced: bool,
    #[serde(default)]
    external: bool,
}

impl Track {
    /// Reads mpv's `track-list` JSON; video tracks are left out.
    pub(super) fn parse_list(json: &str) -> Vec<Self> {
        let Ok(list) = serde_json::from_str::<Vec<MpvTrack>>(json) else {
            return Vec::new();
        };
        list.into_iter()
            .filter_map(|t| {
                let kind = match t.kind.as_str() {
                    "audio" => TrackKind::Audio,
                    "sub" => TrackKind::Sub,
                    _ => return None,
                };
                Some(Self {
                    kind,
                    id: t.id,
                    title: t.title,
                    lang: t.lang,
                    codec: t.codec,
                    channels: t.demux_channel_count,
                    selected: t.selected,
                    forced: t.forced,
                    external: t.external,
                })
            })
            .collect()
    }
}

/// Subtitle formats, by extension, that mpv can add to a video.
const SUBTITLE_EXTENSIONS: &[&str] = &["srt", "ass", "ssa", "vtt", "sub", "sup", "idx", "smi"];

pub fn is_subtitle_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SUBTITLE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

impl Player {
    /// Reads the current list from mpv, so a change made just now is in it.
    pub fn tracks(&self) -> Vec<Track> {
        Track::parse_list(&self.get_string("track-list").unwrap_or_default())
    }

    /// Picks a track, or turns that kind off with `None`.
    pub fn set_track(&self, kind: TrackKind, id: Option<i64>) -> Result<(), String> {
        let value = match id {
            None => "no".to_string(),
            Some(id) => {
                let tracks = self.tracks();
                if !tracks.iter().any(|t| t.kind == kind && t.id == id) {
                    return Err(format!("no such track: {id}"));
                }
                id.to_string()
            }
        };
        self.set_string(kind.property(), &value)
    }

    /// Adds an external subtitle file and shows it. Waits for mpv to read it,
    /// so call it off the main thread.
    pub fn add_subtitle(&self, path: &Path) -> Result<(), String> {
        if !self.is_file_loaded() {
            return Err("no video is open".into());
        }
        self.command_sync(&["sub-add", &path.to_string_lossy(), "cached"])
    }

    /// Loads a video and adds `subtitles` as soon as it is open.
    pub fn load_with_subtitles(&self, video: &Path, subtitles: Vec<PathBuf>) -> Result<(), String> {
        *self.pending_subtitles.lock().unwrap() = subtitles;
        self.load_file(video)
    }

    pub(super) fn add_pending_subtitles(&self) {
        let pending = std::mem::take(&mut *self.pending_subtitles.lock().unwrap());
        for path in pending {
            if let Err(e) = self.command(&["sub-add", &path.to_string_lossy(), "cached"]) {
                eprintln!("[player] failed to add {}: {e}", path.display());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mpv_track_list() {
        let json = r#"[
            {"id":1,"type":"video","selected":true,"codec":"h264"},
            {"id":1,"type":"audio","lang":"eng","codec":"aac","demux-channel-count":6,"selected":true},
            {"id":1,"type":"sub","title":"Signs","forced":true,"external":false,"codec":"ass"}
        ]"#;
        let tracks = Track::parse_list(json);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].kind, TrackKind::Audio);
        assert_eq!(tracks[0].lang.as_deref(), Some("eng"));
        assert_eq!(tracks[0].channels, Some(6));
        assert!(tracks[0].selected);
        assert_eq!(tracks[1].kind, TrackKind::Sub);
        assert!(tracks[1].forced && !tracks[1].selected);
    }

    #[test]
    fn bad_track_list_is_empty() {
        assert!(Track::parse_list("").is_empty());
        assert!(Track::parse_list("{nope").is_empty());
    }

    #[test]
    fn spots_subtitle_files() {
        assert!(is_subtitle_file(Path::new("/tmp/Movie.en.SRT")));
        assert!(!is_subtitle_file(Path::new("/tmp/Movie.mkv")));
        assert!(!is_subtitle_file(Path::new("/tmp/srt")));
    }
}
