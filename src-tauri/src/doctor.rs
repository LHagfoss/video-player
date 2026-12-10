//! `vidp doctor`: what this machine and the running app look like.

use crate::control::{client, socket_path};
use crate::player::{HWDEC, Player};
use crate::video;
use serde_json::{Value, json};

/// The `--json` keys are stable: add some, don't rename any.
pub fn run(json: bool) {
    let (major, minor) = Player::api_version();
    let status = client::running_status();
    let info = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "mpv_api_version": format!("{major}.{minor}"),
        "mpv_version": Player::mpv_version(),
        "hwdec": HWDEC,
        "hwdec_current": status.as_ref().map_or(Value::Null, |s| s["hwdec"].clone()),
        "gpu": video::gpu_name(),
        "socket": socket_path(),
        "running": status.is_some(),
    });
    if json {
        println!("{info}");
        return;
    }
    let text = |key: &str| info[key].as_str().unwrap_or("unknown").to_string();
    println!(
        "VidP: {}\nplatform: {}/{}\nlibmpv: {} (API {})\nhardware decoding: {}\nGPU: {}\ncontrol socket: {} ({})",
        text("version"),
        text("os"),
        text("arch"),
        text("mpv_version"),
        text("mpv_api_version"),
        match info["hwdec_current"].as_str() {
            Some(current) => format!("{HWDEC}, now {current}"),
            None => HWDEC.to_string(),
        },
        text("gpu"),
        text("socket"),
        if status.is_some() {
            "running"
        } else {
            "not running"
        },
    );
}
