use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Status,
    Doctor,
}

impl Command {
    pub fn name(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Doctor => "doctor",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "status" => Some(Self::Status),
            "doctor" => Some(Self::Doctor),
            _ => None,
        }
    }
}

pub enum Action {
    Help(Option<Command>),
    Version,
    Inspect(Command),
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

    while let Some(arg) = input.next() {
        match arg.to_str().ok_or("invalid command or option encoding")? {
            "-h" | "--help" | "help" => help = true,
            "-v" | "--version" => version = true,
            "--json" => json = true,
            "--no-color" => no_color = true,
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

    let action = if help {
        Action::Help(command)
    } else if version {
        Action::Version
    } else if let Some(command) = command {
        Action::Inspect(command)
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
