use super::{Command, Inspection};
use std::{path::PathBuf, process::ExitCode};

pub(in crate::cli) fn run(config: Option<PathBuf>, json: bool, no_color: bool) -> ExitCode {
    let inspection = Inspection::collect(config);
    let unsupported = !inspection.host.supported_target();
    let prerequisite_missing = !inspection.host.openrgb_on_path;
    inspection.finish(
        Command::Doctor,
        json,
        no_color,
        unsupported,
        prerequisite_missing,
    )
}
