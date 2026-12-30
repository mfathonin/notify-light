use super::{Command, HardwareCheck, Inspection};
use std::{path::PathBuf, process::ExitCode};

pub(in crate::cli) fn run(config: Option<PathBuf>, json: bool, no_color: bool) -> ExitCode {
    Inspection::collect(config).finish(
        Command::Status,
        json,
        no_color,
        false,
        false,
        HardwareCheck::default(),
    )
}
