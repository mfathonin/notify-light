use notify_light_core::ring::{Direction, Progress, RingState};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Status,
    Doctor,
    Preview,
}

impl Command {
    pub fn name(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Doctor => "doctor",
            Self::Preview => "preview",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "status" => Some(Self::Status),
            "doctor" => Some(Self::Doctor),
            "preview" => Some(Self::Preview),
            _ => None,
        }
    }
}

pub enum Action {
    Help(Option<Command>),
    Version,
    Status,
    Doctor,
    Preview(RingState),
}

pub struct Args {
    pub invocation: String,
    pub action: Action,
    pub config: Option<PathBuf>,
    pub json: bool,
    pub no_color: bool,
}

pub fn parse(mut input: impl Iterator<Item = OsString>) -> Result<Args, &'static str> {
    let executable = input.next().unwrap_or_default();
    let invocation = match Path::new(&executable).file_name().and_then(|v| v.to_str()) {
        Some("nlight") => "nlight",
        _ => "notify-light",
    }
    .to_owned();

    let mut command = None;
    let mut help = false;
    let mut version = false;
    let mut config = None;
    let mut json = false;
    let mut no_color = false;
    let mut progress = None;
    let mut direction = None;
    let mut idle = false;

    while let Some(arg) = input.next() {
        match arg.to_str().ok_or("invalid command or option encoding")? {
            "-h" | "--help" | "help" => help = true,
            "-v" | "--version" => version = true,
            "--json" => json = true,
            "--no-color" => no_color = true,
            "--idle" => {
                if idle {
                    return Err("idle specified more than once");
                }
                idle = true;
            }
            "--progress" => {
                if progress.is_some() {
                    return Err("progress specified more than once");
                }
                let value = input.next().ok_or("missing progress percentage")?;
                progress = Some(
                    value.to_str().and_then(|s| s.parse::<f64>().ok())
                        .and_then(Progress::from_percent)
                        .ok_or("progress must be a number from 0 to 100")?,
                );
            }
            "--direction" => {
                if direction.is_some() {
                    return Err("direction specified more than once");
                }
                let value = input.next().ok_or("missing direction")?;
                direction = Some(match value.to_str() {
                    Some("forward") => Direction::Forward,
                    Some("reverse") => Direction::Reverse,
                    _ => return Err("direction must be forward or reverse"),
                });
            }
            "-c" | "--config" => {
                if config.is_some() {
                    return Err("configuration path specified more than once");
                }
                let path = input.next().ok_or("missing configuration path")?;
                if path.is_empty() || path.to_string_lossy().starts_with('-') {
                    return Err("missing configuration path; use an explicit relative path for filenames starting with '-'");
                }
                config = Some(PathBuf::from(path));
            }
            value if value.starts_with("--config=") => {
                if config.is_some() {
                    return Err("configuration path specified more than once");
                }
                let path = &value["--config=".len()..];
                if path.is_empty() {
                    return Err("missing configuration path");
                }
                config = Some(PathBuf::from(path));
            }
            value => {
                let next = Command::parse(value).ok_or("unknown command or option")?;
                if command.replace(next).is_some() {
                    return Err("only one command may be specified");
                }
            }
        }
    }

    if help && version {
        return Err("choose either help or version");
    }

    if command != Some(Command::Preview) && (progress.is_some() || direction.is_some() || idle) {
        return Err("preview is required for rendering options");
    }

    let action = if help {
        Action::Help(command)
    } else if version {
        Action::Version
    } else if command == Some(Command::Preview) {
        if config.is_some() {
            return Err("preview does not read configuration");
        }
        match (idle, progress, direction) {
            (true, None, None) => Action::Preview(RingState::Idle),
            (false, Some(progress), direction) => {
                Action::Preview(RingState::Progress(progress, direction.unwrap_or(Direction::Forward)))
            }
            _ => return Err("preview requires --idle or --progress PERCENT; direction applies only to progress"),
        }
    } else if command == Some(Command::Status) {
        Action::Status
    } else if command == Some(Command::Doctor) {
        Action::Doctor
    } else if config.is_some() || json {
        return Err("status or doctor is required for inspection options");
    } else {
        Action::Help(None)
    };

    Ok(Args {
        invocation,
        action,
        config,
        json,
        no_color,
    })
}
