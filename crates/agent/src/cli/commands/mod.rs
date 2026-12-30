pub(super) mod backend;
pub(super) mod configuration;
pub(super) mod doctor;
pub(super) mod editor_schema;
pub mod hardware;
pub(super) mod init;
pub(super) mod preview;
pub(super) mod status;

use super::Command;
use crate::output;
use notify_light_core::{
    config::{Config, ConfigLocation, ConfigState},
    diagnostics::HostInfo,
};
use std::{path::PathBuf, process::ExitCode};

// Common read-only inspection and exit-code handling for status and doctor.
struct Inspection {
    config: ConfigLocation,
    state: ConfigState,
    host: HostInfo,
    validation: Result<Option<Config>, String>,
}

impl Inspection {
    fn collect(path: Option<PathBuf>) -> Self {
        let config = ConfigLocation::resolve(path);
        let state = config.inspect();
        let host = HostInfo::collect();
        let validation = if state == ConfigState::Readable {
            notify_light_core::config::load(&config.path).map(Some)
        } else {
            Ok(None)
        };
        Self {
            config,
            state,
            host,
            validation,
        }
    }

    fn finish(
        self,
        command: Command,
        json: bool,
        no_color: bool,
        unsupported: bool,
        prerequisite_missing: bool,
        hardware: HardwareCheck,
    ) -> ExitCode {
        let invalid = self.config.invalid(self.state)
            || self.validation.is_err()
            || (command == Command::Config && self.state != ConfigState::Readable);
        let exit = if invalid {
            3
        } else if unsupported {
            4
        } else if hardware.error.is_some() {
            5
        } else {
            0
        };

        let result = if invalid || unsupported || hardware.error.is_some() {
            "error"
        } else if self.state == ConfigState::Missing
            || prerequisite_missing
            || (command != Command::Config
                && self
                    .validation
                    .as_ref()
                    .ok()
                    .and_then(|c| c.as_ref())
                    .is_some_and(|c| c.defaults.target.is_none()))
        {
            "warning"
        } else {
            "ok"
        };
        output::print_report(
            command,
            &self.config,
            self.state,
            &self.host,
            result,
            self.state == ConfigState::Readable && self.validation.is_ok(),
            self.validation
                .as_ref()
                .ok()
                .and_then(|c| c.as_ref())
                .is_some_and(|c| c.defaults.target.is_some()),
            hardware.state,
            json,
            no_color,
        );

        if invalid {
            if self.state == ConfigState::Missing {
                eprintln!("error: configuration file is missing; run nlight init");
            } else if let Err(error) = self.validation {
                eprintln!("error: {error}");
            } else {
                eprintln!("error: configuration path is not a readable regular file");
            }
        }
        if unsupported {
            eprintln!("error: the initial release target is Linux x86_64");
        }

        if let Some(error) = hardware.error {
            eprintln!("error: {error}");
        }
        ExitCode::from(exit)
    }
}

pub(super) fn validate(config: Option<PathBuf>, json: bool, no_color: bool) -> ExitCode {
    Inspection::collect(config).finish(
        Command::Config,
        json,
        no_color,
        false,
        false,
        HardwareCheck::default(),
    )
}

struct HardwareCheck {
    state: &'static str,
    error: Option<String>,
}

impl Default for HardwareCheck {
    fn default() -> Self {
        Self {
            state: "not_checked",
            error: None,
        }
    }
}
