//! User settings: one small JSON file in the app config dir. A missing or
//! unreadable file means defaults, so startup never depends on it.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Mirrored in `src/ipc/settings.ts`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Seconds the arrow keys skip.
    pub seek_step: f64,
    /// Two-finger horizontal scroll seeks.
    pub scroll_seek: bool,
    /// Two-finger vertical scroll changes the volume.
    pub scroll_volume: bool,
    /// Multiplier on scroll distance.
    pub scroll_speed: f64,
    /// mpv `sub-scale`.
    pub sub_scale: f64,
    /// Trackpad taps on hover, press and snap.
    pub haptics: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            seek_step: 5.0,
            scroll_seek: true,
            scroll_volume: true,
            scroll_speed: 1.0,
            sub_scale: 1.0,
            haptics: true,
        }
    }
}

impl Settings {
    /// Pulls hand-edited values back into the range the UI offers.
    fn clamped(mut self) -> Self {
        self.seek_step = self.seek_step.clamp(1.0, 60.0);
        self.scroll_speed = self.scroll_speed.clamp(0.25, 3.0);
        self.sub_scale = self.sub_scale.clamp(0.5, 3.0);
        self
    }
}

pub struct SettingsStore {
    path: PathBuf,
    current: Mutex<Settings>,
}

impl SettingsStore {
    pub fn load(path: PathBuf) -> Self {
        let current = Mutex::new(read(&path));
        Self { path, current }
    }

    pub fn get(&self) -> Settings {
        self.current.lock().unwrap().clone()
    }

    /// Keeps the new values for this session even if saving them fails.
    pub fn set(&self, next: Settings) -> Result<Settings, String> {
        let next = next.clamped();
        let mut current = self.current.lock().unwrap();
        *current = next.clone();
        write(&self.path, &next).map_err(|e| format!("couldn't save settings: {e}"))?;
        Ok(next)
    }
}

fn read(path: &Path) -> Settings {
    let Ok(text) = fs::read_to_string(path) else {
        return Settings::default();
    };
    match serde_json::from_str::<Settings>(&text) {
        Ok(settings) => settings.clamped(),
        Err(e) => {
            eprintln!("[settings] ignoring {}: {e}", path.display());
            Settings::default()
        }
    }
}

/// Writes a temp file and renames it, so a crash can't leave half a file.
fn write(path: &Path, settings: &Settings) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(settings)?)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vidp-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("settings.json")
    }

    #[test]
    fn survives_a_reload() {
        let path = temp_file("reload");
        let store = SettingsStore::load(path.clone());
        assert_eq!(store.get(), Settings::default());
        let saved = store
            .set(Settings {
                seek_step: 10.0,
                scroll_volume: false,
                ..Settings::default()
            })
            .unwrap();
        assert_eq!(SettingsStore::load(path).get(), saved);
    }

    #[test]
    fn corrupt_file_falls_back_to_defaults() {
        let path = temp_file("corrupt");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{nope").unwrap();
        assert_eq!(read(&path), Settings::default());
    }

    #[test]
    fn partial_file_keeps_defaults_and_clamps() {
        let path = temp_file("partial");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, r#"{"sub_scale": 99, "unknown": 1}"#).unwrap();
        let expected = Settings {
            sub_scale: 3.0,
            ..Settings::default()
        };
        assert_eq!(read(&path), expected);
    }
}
