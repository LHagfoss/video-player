//! The local control socket: how `vidp ctl`, and a second `vidp <file>`, talk
//! to the running app. One JSON request per line, one JSON answer per line.

pub mod client;
pub mod server;

use crate::player::TrackKind;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Request {
    Status,
    /// Opens `path`, if any, and brings the window to the front.
    Open {
        path: Option<PathBuf>,
    },
    Play,
    Pause,
    Toggle,
    Seek {
        to: SeekTarget,
    },
    Volume {
        percent: f64,
    },
    /// `id: None` turns that kind of track off.
    Track {
        kind: TrackKind,
        id: Option<i64>,
    },
    SubAdd {
        path: PathBuf,
    },
    SubDelay {
        seconds: f64,
    },
    Screenshot {
        path: PathBuf,
    },
    WindowShot {
        path: PathBuf,
    },
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeekTarget {
    /// Seconds from the start.
    Absolute(f64),
    /// Seconds from here.
    Relative(f64),
    Percent(f64),
}

/// `result` holds the command's data when `ok`, `error` the reason when not.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Response {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Where the socket lives. `VIDP_SOCKET` overrides it; dev builds get their
/// own, so they never take over the installed app.
pub fn socket_path() -> PathBuf {
    if let Some(path) = std::env::var_os("VIDP_SOCKET").filter(|p| !p.is_empty()) {
        return PathBuf::from(path);
    }
    runtime_dir().join(if cfg!(debug_assertions) {
        "vidp-dev.sock"
    } else {
        "vidp.sock"
    })
}

/// The per-user temp dir. Asks the system rather than reading `$TMPDIR`, which
/// agents and shells often change, so the app and the CLI always agree.
#[cfg(target_os = "macos")]
fn runtime_dir() -> PathBuf {
    use std::ffi::{OsStr, c_char, c_int};
    use std::os::unix::ffi::OsStrExt;

    const CS_DARWIN_USER_TEMP_DIR: c_int = 65537;
    unsafe extern "C" {
        fn confstr(name: c_int, buf: *mut c_char, len: usize) -> usize;
    }
    let mut buf = [0_u8; 1024];
    let len = unsafe {
        confstr(
            CS_DARWIN_USER_TEMP_DIR,
            buf.as_mut_ptr().cast::<c_char>(),
            buf.len(),
        )
    };
    // `len` counts the closing NUL.
    if len > 1 && len <= buf.len() {
        PathBuf::from(OsStr::from_bytes(&buf[..len - 1]))
    } else {
        std::env::temp_dir()
    }
}

#[cfg(not(target_os = "macos"))]
fn runtime_dir() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_survive_the_wire() {
        for request in [
            Request::Status,
            Request::Open { path: None },
            Request::Seek {
                to: SeekTarget::Percent(42.0),
            },
            Request::Track {
                kind: TrackKind::Sub,
                id: None,
            },
        ] {
            let json = serde_json::to_string(&request).unwrap();
            assert_eq!(serde_json::from_str::<Request>(&json).unwrap(), request);
        }
    }

    #[test]
    fn wire_format_is_stable() {
        let json = serde_json::to_string(&Request::Seek {
            to: SeekTarget::Relative(-5.0),
        })
        .unwrap();
        assert_eq!(json, r#"{"cmd":"seek","to":{"relative":-5.0}}"#);
    }
}
