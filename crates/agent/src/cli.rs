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

pub fn print_help(invocation: &str, command: Option<Command>) {
    if let Some(command) = command {
        let description = match command {
            Command::Status => "Inspect local configuration availability and agent foundation status.",
            Command::Doctor => "Check the host target and optional OpenRGB executable without probing hardware.",
        };
        println!("{description}\n\nUsage: {invocation} {} [OPTIONS]\n\nOptions:", command.name());
    } else {
        println!(
            "notify-light {}\nPower-aware visual notifications for infrastructure.\n\nUsage: {invocation} [OPTIONS] [COMMAND]\n\nCommands:\n  status   Inspect local agent foundation status\n  doctor   Check host and prerequisites\n  help     Show command help\n\nOptions:",
            env!("CARGO_PKG_VERSION")
        );
    }

    println!(
        "  -c, --config <PATH>  Configuration path [default: /etc/notify-light/config.toml]\n  --json               Output inspection report as JSON\n  --no-color           Disable terminal colors\n  -v, --version        Print version\n  -h, --help           Print help"
    );
}
