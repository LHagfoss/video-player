use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum CliAction {
    Run { file: Option<PathBuf> },
    Bench { file: PathBuf, json: bool },
    Doctor { json: bool },
    Help,
}

pub fn parse_args() -> Result<CliAction, String> {
    use lexopt::prelude::*;

    // Filter out macOS LaunchServices `-psn_*` process serial number flags
    // before handing args to lexopt (otherwise lexopt parses `-p -s -n ...`).
    let args: Vec<std::ffi::OsString> = std::env::args_os()
        .skip(1)
        .filter(|a| !a.to_string_lossy().starts_with("-psn_"))
        .collect();
    let mut parser = lexopt::Parser::from_iter(args);
    let mut subcmd: Option<String> = None;
    let mut positionals: Vec<String> = Vec::new();
    let mut json = false;

    while let Some(arg) = parser.next().map_err(|e| e.to_string())? {
        match arg {
            Short('h') | Long("help") => return Ok(CliAction::Help),
            Long("json") => json = true,
            Value(val) => {
                let s = val.to_string_lossy().into_owned();
                if subcmd.is_none() && matches!(s.as_str(), "bench" | "doctor") {
                    subcmd = Some(s);
                } else {
                    positionals.push(s);
                }
            }
            other => {
                return Err(format!("unexpected argument: {other:?}"));
            }
        }
    }

    match subcmd.as_deref() {
        Some("bench") => {
            let file = positionals
                .into_iter()
                .next()
                .ok_or_else(|| "usage: vidp bench <file> [--json]".to_string())?;
            let path = PathBuf::from(file);
            if !path.exists() {
                return Err(format!("file not found: {}", path.display()));
            }
            Ok(CliAction::Bench { file: path, json })
        }
        Some("doctor") => Ok(CliAction::Doctor { json }),
        _ => {
            let file = positionals.into_iter().next().map(PathBuf::from);
            Ok(CliAction::Run { file })
        }
    }
}

pub fn usage() -> &'static str {
    "vidp [file]\nvidp bench <file> [--json]\nvidp doctor [--json]"
}
