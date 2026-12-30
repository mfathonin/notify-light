use super::hardware_args::HardwareArgs;
use crate::backend::lifecycle::Operation;
use notify_light_core::{config::EditorSchema, ring::{Direction, Progress}};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Status,
    Doctor,
    Preview,
    Devices,
    Test,
    Benchmark,
    Agent,
    Init,
    Config,
    Backend,
}

impl Command {
    pub fn name(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Doctor => "doctor",
            Self::Preview => "preview",
            Self::Devices => "devices",
            Self::Test => "test",
            Self::Benchmark => "benchmark",
            Self::Agent => "agent",
            Self::Init => "init",
            Self::Config => "config validate",
            Self::Backend => "backend",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "status" => Some(Self::Status),
            "doctor" => Some(Self::Doctor),
            "preview" => Some(Self::Preview),
            "devices" => Some(Self::Devices),
            "test" => Some(Self::Test),
            "benchmark" => Some(Self::Benchmark),
            "agent" => Some(Self::Agent),
            "init" => Some(Self::Init),
            "config" => Some(Self::Config),
            "backend" => Some(Self::Backend),
            _ => None,
        }
    }
}

pub enum Action {
    Help(Option<Command>),
    Version,
    Status,
    Doctor,
    Validate,
    ConfigSchema(EditorSchema),
    Backend { operation: Operation, id: Option<String> },
    Init {
        offline: bool,
        dry_run: bool,
    },
    Hardware {
        command: Command,
        hardware: HardwareArgs,
        direction: Option<Direction>,
        progress: Option<Progress>,
        complete: bool,
    },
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
    let mut schema = None;
    let mut schema_kind = None;
    let mut backend_operation = None;
    let mut backend_id = None;
    let mut help = false;
    let mut version = false;
    let mut config = None;
    let mut json = false;
    let mut no_color = false;
    let mut progress = None;
    let mut direction = None;
    let mut idle = false;
    let mut complete = false;
    let mut hardware = HardwareArgs::default();
    let (mut offline, mut dry_run, mut validate, mut probe) = (false, false, false, false);

    while let Some(arg) = input.next() {
        match arg.to_str().ok_or("invalid command or option encoding")? {
            "-h" | "--help" | "help" => help = true,
            "-v" | "--version" => version = true,
            "--json" => json = true,
            "--no-color" => no_color = true,
            "--offline" if !offline => offline = true,
            "--modular" => return Err("init generates a single file; use explicit include paths for modular configuration"),
            "--dry-run" if !dry_run => dry_run = true,
            "--hardware" if !probe => probe = true,
            "validate" if command == Some(Command::Config) && !validate && schema.is_none() => validate = true,
            "schema" if command == Some(Command::Config) && !validate && schema.is_none() => {
                schema = Some(EditorSchema::Root);
            }
            value if command == Some(Command::Config) && schema.is_some() && !value.starts_with('-') => {
                if schema_kind.is_some() {
                    return Err("only one schema document may be specified");
                }
                let kind = EditorSchema::parse(value)
                    .ok_or("schema requires root, fragment, backends, layouts, presets or devices")?;
                schema_kind = Some(kind);
            }
            "--idle" => {
                if idle {
                    return Err("idle specified more than once");
                }
                idle = true;
            }
            "--complete" => {
                if complete {
                    return Err("complete specified more than once");
                }
                complete = true;
            }
            "--progress" => {
                if progress.is_some() {
                    return Err("progress specified more than once");
                }
                let value = input.next().ok_or("missing progress percentage")?;
                progress = Some(
                    value
                        .to_str()
                        .and_then(|s| s.parse::<f64>().ok())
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
            value if command == Some(Command::Backend) && !value.starts_with('-') => {
                if backend_operation.is_none() {
                    backend_operation = Some(match value {
                        "list" => Operation::List,
                        "status" => Operation::Status,
                        "suspend" => Operation::Suspend,
                        "resume" => Operation::Resume,
                        _ => return Err("backend requires list, status, suspend or resume"),
                    });
                } else if backend_id.replace(value.to_owned()).is_some() {
                    return Err("only one backend identifier may be specified");
                }
            }
            value => {
                if hardware.parse(value, &mut input)? {
                    continue;
                }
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

    let render_command = matches!(
        command,
        Some(Command::Preview | Command::Test | Command::Benchmark)
    );
    let hardware_command = matches!(
        command,
        Some(Command::Preview | Command::Devices | Command::Test | Command::Benchmark | Command::Agent)
    );
    if (!render_command && direction.is_some())
        || (command != Some(Command::Preview) && (progress.is_some() || idle || complete))
    {
        return Err("rendering options are not valid for this command");
    }
    if (offline || dry_run) && command != Some(Command::Init) {
        return Err("initialization options require init");
    }
    if probe && command != Some(Command::Doctor) {
        return Err("--hardware requires doctor");
    }
    if !hardware_command && !probe && hardware.used() {
        return Err("hardware options require a hardware command");
    }

    let action = if help {
        Action::Help(command)
    } else if version {
        Action::Version
    } else if hardware_command || probe {
        let command = command.expect("hardware command");
        hardware.validate(command, json)?;
        if command == Command::Preview
            && (u8::from(idle) + u8::from(progress.is_some()) + u8::from(complete) != 1
                || (progress.is_none() && direction.is_some()))
        {
            return Err(
                "preview requires exactly one of --idle, --progress PERCENT or --complete; direction applies only to progress",
            );
        }
        if command == Command::Agent && json {
            return Err("agent does not accept --json; use one event per input line");
        }
        Action::Hardware {
            command,
            hardware,
            direction,
            progress,
            complete,
        }
    } else if command == Some(Command::Backend) {
        let operation = backend_operation.ok_or("backend requires list, status, suspend or resume")?;
        if operation == Operation::List && backend_id.is_some() {
            return Err("backend list does not accept an identifier");
        }
        if json && !matches!(operation, Operation::List | Operation::Status) {
            return Err("--json is available only with backend list/status");
        }
        Action::Backend { operation, id: backend_id }
    } else if command == Some(Command::Init) {
        if json {
            return Err("--json is unavailable with init");
        }
        Action::Init { offline, dry_run }
    } else if command == Some(Command::Config) {
        if let Some(kind) = schema {
            if config.is_some() {
                return Err("config schema does not read a configuration file");
            }
            Action::ConfigSchema(schema_kind.unwrap_or(kind))
        } else if validate {
            Action::Validate
        } else {
            return Err("config requires validate or schema");
        }
    } else if command == Some(Command::Status) {
        Action::Status
    } else if command == Some(Command::Doctor) {
        Action::Doctor
    } else if config.is_some() || json {
        return Err("a command is required for inspection options");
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
