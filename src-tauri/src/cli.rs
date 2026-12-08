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

    let mut parser = lexopt::Parser::from_env();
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
                // Ignore macOS LaunchServices -psn_* flags when launched from Finder.
                if let Short('p') = other {
                    continue;
                }
                return Err(format!("unexpected argument: {other:?}"));
            }
        }
    }

    match subcmd.as_deref() {
        Some("bench") => {
            let file = positionals
                .into_iter()
                .next()
                .ok_or_else(|| "usage: video-player bench <file> [--json]".to_string())?;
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
    "video-player [file]\nvideo-player bench <file> [--json]\nvideo-player doctor [--json]"
}
