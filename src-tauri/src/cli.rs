use crate::control::{Request, SeekTarget};
use crate::player::TrackKind;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub enum CliAction {
    Run { file: Option<PathBuf> },
    Bench { file: PathBuf, json: bool },
    Doctor { json: bool },
    Ctl { request: Request, json: bool },
    Help,
}

/// An error and the exit code it ends with.
#[derive(Debug, Clone, PartialEq)]
pub struct CliError {
    pub message: String,
    pub code: i32,
}

impl CliError {
    /// Wrong arguments.
    pub fn usage(message: impl Into<String>) -> Self {
        Self::new(message, 1)
    }

    /// No running VidP, or no such file.
    pub fn missing(message: impl Into<String>) -> Self {
        Self::new(message, 2)
    }

    /// The running VidP, or mpv, refused.
    pub fn player(message: impl Into<String>) -> Self {
        Self::new(message, 3)
    }

    fn new(message: impl Into<String>, code: i32) -> Self {
        Self {
            message: message.into(),
            code,
        }
    }

    pub fn print(&self, json: bool) {
        if json {
            println!(
                "{}",
                serde_json::json!({ "ok": false, "error": self.message, "code": self.code })
            );
        } else {
            eprintln!("error: {}", self.message);
        }
    }
}

pub fn parse_args() -> Result<CliAction, CliError> {
    parse_args_from(std::env::args_os().skip(1))
}

fn parse_args_from<I>(raw_args: I) -> Result<CliAction, CliError>
where
    I: IntoIterator<Item = OsString>,
{
    use lexopt::prelude::*;

    // Filter out macOS LaunchServices `-psn_*` process serial number flags
    // before handing args to lexopt (otherwise lexopt parses `-p -s -n ...`).
    let args: Vec<OsString> = raw_args
        .into_iter()
        .filter(|a| !a.to_string_lossy().starts_with("-psn_"))
        .collect();
    let usage = |e: lexopt::Error| CliError::usage(e.to_string());
    let mut parser = lexopt::Parser::from_args(args);
    let mut subcmd: Option<String> = None;
    let mut positionals: Vec<OsString> = Vec::new();
    let mut json = false;

    while let Some(arg) = parser.next().map_err(usage)? {
        match arg {
            Short('h') | Long("help") => return Ok(CliAction::Help),
            Long("json") => json = true,
            // Taken raw, because `ctl seek -5` is not an option.
            Value(val) if subcmd.is_none() && positionals.is_empty() && val == "ctl" => {
                let rest = parser.raw_args().map_err(usage)?.collect();
                return parse_ctl(rest, json);
            }
            Value(val)
                if subcmd.is_none()
                    && positionals.is_empty()
                    && (val == "bench" || val == "doctor") =>
            {
                subcmd = Some(val.to_string_lossy().into_owned());
            }
            Value(val) => positionals.push(val),
            other => {
                return Err(CliError::usage(other.unexpected().to_string()));
            }
        }
    }

    let file = positionals.into_iter().next();
    match subcmd.as_deref() {
        Some("bench") => {
            let file = file.ok_or_else(|| CliError::usage("usage: vidp bench <file> [--json]"))?;
            Ok(CliAction::Bench {
                file: existing_file(&file)?,
                json,
            })
        }
        Some("doctor") => Ok(CliAction::Doctor { json }),
        _ => {
            let file = match file {
                // Anything mpv can stream.
                Some(url) if url.to_string_lossy().contains("://") => Some(PathBuf::from(url)),
                Some(file) => Some(existing_file(&file)?),
                None => None,
            };
            Ok(CliAction::Run { file })
        }
    }
}

const CTL_USAGE: &str = "usage: vidp ctl status | play | pause | toggle | seek <1:23|+10|-5|42%> \
| volume <0-100> | track audio|sub <id|off> | sub-add <file> | sub-delay <seconds> \
| screenshot <out.png> | window-shot <out.png> | quit";

fn parse_ctl(args: Vec<OsString>, mut json: bool) -> Result<CliAction, CliError> {
    let args: Vec<OsString> = args
        .into_iter()
        .filter(|a| {
            json |= a == "--json";
            a != "--json"
        })
        .collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        return Ok(CliAction::Help);
    }
    let words: Vec<_> = args.iter().map(|a| a.to_string_lossy()).collect();
    let words: Vec<&str> = words.iter().map(|w| &**w).collect();

    let request = match words[..] {
        ["status"] => Request::Status,
        ["play"] => Request::Play,
        ["pause"] => Request::Pause,
        ["toggle"] => Request::Toggle,
        ["quit"] => Request::Quit,
        ["seek", to] => Request::Seek {
            to: parse_seek(to)
                .ok_or_else(|| CliError::usage(format!("not a time: {to} (1:23, +10, -5, 42%)")))?,
        },
        ["volume", value] => Request::Volume {
            percent: parse_number(value)
                .filter(|v| (0.0..=100.0).contains(v))
                .ok_or_else(|| CliError::usage(format!("not a volume: {value} (0-100)")))?,
        },
        ["track", kind, id] => {
            Request::Track {
                kind: match kind {
                    "audio" => TrackKind::Audio,
                    "sub" => TrackKind::Sub,
                    _ => {
                        return Err(CliError::usage(format!(
                            "not a track kind: {kind} (audio, sub)"
                        )));
                    }
                },
                id: match id {
                    "off" => None,
                    id => Some(id.parse().map_err(|_| {
                        CliError::usage(format!("not a track: {id} (a number, off)"))
                    })?),
                },
            }
        }
        ["sub-add", _] => Request::SubAdd {
            path: existing_file(&args[1])?,
        },
        ["sub-delay", value] => Request::SubDelay {
            seconds: parse_number(value)
                .ok_or_else(|| CliError::usage(format!("not a number of seconds: {value}")))?,
        },
        ["screenshot", _] => Request::Screenshot {
            path: output_png(&args[1])?,
        },
        ["window-shot", _] => Request::WindowShot {
            path: output_png(&args[1])?,
        },
        _ => return Err(CliError::usage(CTL_USAGE)),
    };
    Ok(CliAction::Ctl { request, json })
}

/// Absolute, because the running app has another working directory.
fn existing_file(file: &OsString) -> Result<PathBuf, CliError> {
    std::path::absolute(file)
        .ok()
        .filter(|p| p.exists())
        .ok_or_else(|| CliError::missing(format!("file not found: {}", file.to_string_lossy())))
}

/// Only `.png`, so a typo never overwrites a video.
fn output_png(file: &OsString) -> Result<PathBuf, CliError> {
    let path = Path::new(file);
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        return Err(CliError::usage(format!(
            "not a .png file: {}",
            path.display()
        )));
    }
    let path = std::path::absolute(path).map_err(|e| CliError::usage(e.to_string()))?;
    if !path.parent().is_some_and(Path::is_dir) {
        return Err(CliError::missing(format!(
            "no such folder for: {}",
            path.display()
        )));
    }
    Ok(path)
}

fn parse_number(s: &str) -> Option<f64> {
    s.parse::<f64>().ok().filter(|n| n.is_finite())
}

fn parse_seek(s: &str) -> Option<SeekTarget> {
    if let Some(percent) = s.strip_suffix('%') {
        return parse_number(percent)
            .filter(|p| (0.0..=100.0).contains(p))
            .map(SeekTarget::Percent);
    }
    if let Some(forward) = s.strip_prefix('+') {
        return parse_time(forward).map(SeekTarget::Relative);
    }
    if let Some(back) = s.strip_prefix('-') {
        return parse_time(back).map(|t| SeekTarget::Relative(-t));
    }
    parse_time(s).map(SeekTarget::Absolute)
}

/// `83`, `1:23` or `1:02:03`, in seconds.
fn parse_time(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() > 3 || s.starts_with(['+', '-']) {
        return None;
    }
    parts.iter().try_fold(0.0, |total, part| {
        parse_number(part)
            .filter(|n| *n >= 0.0)
            .map(|n| total * 60.0 + n)
    })
}

pub fn usage() -> &'static str {
    "vidp [file|url]                       open, in the running VidP if there is one
vidp ctl status [--json]              what is playing, its tracks and the window
vidp ctl play | pause | toggle
vidp ctl seek <1:23 | +10 | -5 | 42%>
vidp ctl volume <0-100>
vidp ctl track audio|sub <id|off>     ids are in the status
vidp ctl sub-add <file>               show an external subtitle file
vidp ctl sub-delay <seconds>
vidp ctl screenshot <out.png>         the video frame
vidp ctl window-shot <out.png>        the whole window with its controls
vidp ctl quit
vidp bench <file> [--json]            measure startup
vidp doctor [--json]                  check the setup

exit codes: 0 ok, 1 usage, 2 not running or file not found, 3 player error"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<CliAction, CliError> {
        parse_args_from(args.iter().map(OsString::from))
    }

    fn ctl(args: &[&str]) -> Request {
        let full: Vec<&str> = std::iter::once("ctl").chain(args.iter().copied()).collect();
        match parse(&full).unwrap() {
            CliAction::Ctl { request, .. } => request,
            other => panic!("not ctl: {other:?}"),
        }
    }

    #[test]
    fn parses_doctor_json() {
        let action = parse(&["doctor", "--json"]).unwrap();
        assert!(matches!(action, CliAction::Doctor { json: true }));
    }

    #[test]
    fn filters_macos_psn_flag() {
        let action = parse(&["-psn_0_123456"]).unwrap();
        assert!(matches!(action, CliAction::Run { file: None }));
    }

    #[test]
    fn opens_files_and_urls() {
        let action = parse(&["Cargo.toml"]).unwrap();
        assert!(matches!(action, CliAction::Run { file: Some(ref p) } if p.is_absolute()));
        let action = parse(&["https://example.com/a.mp4"]).unwrap();
        assert!(matches!(
            action,
            CliAction::Run { file: Some(ref p) } if p == Path::new("https://example.com/a.mp4")
        ));
        assert_eq!(parse(&["/nope/movie.mp4"]).unwrap_err().code, 2);
    }

    #[test]
    fn parses_seeks() {
        let seek = |s: &str| match ctl(&["seek", s]) {
            Request::Seek { to } => to,
            other => panic!("not seek: {other:?}"),
        };
        assert_eq!(seek("1:23"), SeekTarget::Absolute(83.0));
        assert_eq!(seek("1:02:03"), SeekTarget::Absolute(3723.0));
        assert_eq!(seek("12.5"), SeekTarget::Absolute(12.5));
        assert_eq!(seek("+10"), SeekTarget::Relative(10.0));
        assert_eq!(seek("-5"), SeekTarget::Relative(-5.0));
        assert_eq!(seek("42%"), SeekTarget::Percent(42.0));
        for bad in ["", "abc", "1:2:3:4", "--5", "101%", "nan", "1:-2"] {
            assert_eq!(parse(&["ctl", "seek", bad]).unwrap_err().code, 1, "{bad}");
        }
    }

    #[test]
    fn parses_tracks() {
        let track = |kind, id| Request::Track { kind, id };
        assert_eq!(
            ctl(&["track", "audio", "2"]),
            track(TrackKind::Audio, Some(2))
        );
        assert_eq!(ctl(&["track", "sub", "off"]), track(TrackKind::Sub, None));
        assert_eq!(parse(&["ctl", "track", "video", "1"]).unwrap_err().code, 1);
    }

    #[test]
    fn ctl_json_goes_anywhere() {
        for args in [
            ["ctl", "status", "--json"],
            ["ctl", "--json", "status"],
            ["--json", "ctl", "status"],
        ] {
            assert!(matches!(
                parse(&args).unwrap(),
                CliAction::Ctl {
                    request: Request::Status,
                    json: true
                }
            ));
        }
    }

    #[test]
    fn shots_only_write_png() {
        assert_eq!(
            parse(&["ctl", "screenshot", "movie.mkv"]).unwrap_err().code,
            1
        );
        assert_eq!(
            parse(&["ctl", "window-shot", "/nope/a.png"])
                .unwrap_err()
                .code,
            2
        );
        assert!(matches!(
            ctl(&["window-shot", "a.png"]),
            Request::WindowShot { ref path } if path.is_absolute()
        ));
    }

    #[test]
    fn rejects_unknown_ctl() {
        for args in [
            vec!["ctl"],
            vec!["ctl", "dance"],
            vec!["ctl", "volume", "101"],
        ] {
            assert_eq!(parse(&args).unwrap_err().code, 1);
        }
    }
}
