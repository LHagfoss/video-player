//! Chapters of the open file.

use serde::{Deserialize, Serialize};

/// Mirrored in `src/ipc/player.ts`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chapter {
    #[serde(default)]
    pub title: Option<String>,
    /// Seconds.
    pub time: f64,
}

impl Chapter {
    /// Reads mpv's `chapter-list` JSON.
    pub fn parse_list(json: &str) -> Vec<Self> {
        serde_json::from_str(json).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_chapters() {
        let list = Chapter::parse_list(r#"[{"title":"Intro","time":0.0},{"time":12.5}]"#);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].title.as_deref(), Some("Intro"));
        assert_eq!(list[1].time, 12.5);
        assert!(Chapter::parse_list("").is_empty());
    }
}
