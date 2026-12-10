//! The CLI side of the control socket.

use super::{Request, Response, socket_path};
use crate::cli::CliError;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

/// Longest wait for an answer; a screenshot of a 4K file takes a moment.
const TIMEOUT: Duration = Duration::from_secs(15);

fn connect() -> Option<UnixStream> {
    UnixStream::connect(socket_path()).ok()
}

fn exchange(mut stream: UnixStream, request: &Request) -> Result<Option<Value>, CliError> {
    let failed = |e: std::io::Error| CliError::player(format!("VidP didn't answer: {e}"));
    stream.set_read_timeout(Some(TIMEOUT)).map_err(failed)?;
    let mut line = serde_json::to_string(request).map_err(|e| CliError::player(e.to_string()))?;
    line.push('\n');
    stream.write_all(line.as_bytes()).map_err(failed)?;

    let mut answer = String::new();
    BufReader::new(stream)
        .read_line(&mut answer)
        .map_err(failed)?;
    let response: Response = serde_json::from_str(&answer)
        .map_err(|e| CliError::player(format!("bad answer from VidP: {e}")))?;
    if response.ok {
        Ok(response.result)
    } else {
        Err(CliError::player(
            response.error.unwrap_or_else(|| "unknown error".into()),
        ))
    }
}

fn send(request: &Request) -> Result<Option<Value>, CliError> {
    let stream = connect().ok_or_else(|| CliError::missing("VidP is not running"))?;
    exchange(stream, request)
}

/// Hands a file to the running app. `false` when there is none to take it.
pub fn forward_open(path: Option<PathBuf>) -> Result<bool, CliError> {
    match connect() {
        Some(stream) => exchange(stream, &Request::Open { path }).map(|_| true),
        None => Ok(false),
    }
}

/// The running app's status, for `doctor`.
pub fn running_status() -> Option<Value> {
    send(&Request::Status).ok().flatten()
}

/// Runs `vidp ctl ...` and prints the answer. Returns the exit code.
pub fn run_ctl(request: &Request, json: bool) -> i32 {
    match send(request) {
        Ok(result) => {
            print_result(request, result.as_ref(), json);
            0
        }
        Err(e) => {
            e.print(json);
            e.code
        }
    }
}

fn print_result(request: &Request, result: Option<&Value>, json: bool) {
    match (request, result) {
        (Request::Status, Some(status)) if json => println!("{status}"),
        (Request::Status, Some(status)) => print!("{}", describe(status)),
        (_, Some(result)) if json => {
            let mut out = json!({ "ok": true });
            if let (Some(out), Some(result)) = (out.as_object_mut(), result.as_object()) {
                out.extend(result.clone());
            }
            println!("{out}");
        }
        (_, Some(result)) => {
            if let Some(path) = result["path"].as_str() {
                println!("{path}");
            }
        }
        (_, None) if json => println!("{}", json!({ "ok": true })),
        (_, None) => {}
    }
}

fn clock(seconds: &Value) -> String {
    let total = seconds.as_f64().unwrap_or(0.0).max(0.0) as u64;
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// The status in a few readable lines.
fn describe(status: &Value) -> String {
    let Some(path) = status["path"].as_str() else {
        return match status["error"].as_str() {
            Some(error) => format!("nothing open ({error})\n"),
            None => "nothing open\n".into(),
        };
    };
    let state = if status["eof"] == true {
        "ended"
    } else if status["paused"] == true {
        "paused"
    } else {
        "playing"
    };
    let mut out = format!(
        "{path}\n{state} {} / {}, volume {}%{}\n",
        clock(&status["time_pos"]),
        clock(&status["duration"]),
        status["volume"].as_f64().unwrap_or(0.0).round(),
        if status["muted"] == true {
            " (muted)"
        } else {
            ""
        },
    );
    for track in status["tracks"].as_array().into_iter().flatten() {
        let text = |key: &str| track[key].as_str().unwrap_or("");
        let id = track["id"].to_string();
        let words: Vec<&str> = [
            text("kind"),
            &id,
            text("lang"),
            text("title"),
            text("codec"),
        ]
        .into_iter()
        .filter(|w| !w.is_empty())
        .collect();
        out.push_str(if track["selected"] == true {
            "* "
        } else {
            "  "
        });
        out.push_str(&words.join(" "));
        out.push('\n');
    }
    out
}
