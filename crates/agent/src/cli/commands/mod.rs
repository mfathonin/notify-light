pub mod hardware;
pub(super) mod doctor;
pub(super) mod preview;
pub(super) mod status;

use super::Command;
use crate::output;
use notify_light_core::{
    config::{ConfigLocation, ConfigState},
    diagnostics::HostInfo,
};
use std::{path::PathBuf, process::ExitCode};

// Common read-only inspection and exit-code handling for status and doctor.
struct Inspection {
    config: ConfigLocation,
    state: ConfigState,
    host: HostInfo,
}

impl Inspection {
    fn collect(path: Option<PathBuf>) -> Self {
        let config = ConfigLocation::resolve(path);
        let state = config.inspect();
        let host = HostInfo::collect();
        Self { config, state, host }
    }

    fn finish(
        self,
        command: Command,
        json: bool,
        no_color: bool,
        unsupported: bool,
        prerequisite_missing: bool,
    ) -> ExitCode {
        let invalid = self.config.invalid(self.state);
        let exit = if invalid {
            3
        } else if unsupported {
            4
        } else {
            0
        };

        let result = if invalid || unsupported {
            "error"
        } else if self.state == ConfigState::Missing || prerequisite_missing {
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
            json,
            no_color,
        );

        if invalid {
            if self.state == ConfigState::Missing {
                eprintln!("error: explicitly selected configuration file is missing");
            } else {
                eprintln!("error: configuration path is not a readable regular file");
            }
        }
        if unsupported {
            eprintln!("error: the initial release target is Linux x86_64");
        }

        ExitCode::from(exit)
    }
}
