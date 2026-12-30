use super::{Command, HardwareCheck, Inspection};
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
        HardwareCheck::default(),
    )
}

pub(in crate::cli) fn probe(
    config: Option<PathBuf>,
    json: bool,
    no_color: bool,
    hardware: crate::cli::hardware_args::HardwareArgs,
) -> ExitCode {
    let inspection = Inspection::collect(config);
    let unsupported = !inspection.host.supported_target();
    let prerequisite_missing = !inspection.host.openrgb_on_path;
    let mut check = HardwareCheck::default();
    if !unsupported && !inspection.config.invalid(inspection.state) {
        if let Ok(config) = &inspection.validation {
            let fallback = notify_light_core::config::Config::template();
            let config = config.as_ref().unwrap_or(&fallback);
            let result = (|| {
                let device = config.device(hardware.target_id.as_deref())?;
                let endpoint = hardware.endpoint(config, device);
                let lifecycle = crate::backend::lifecycle::policy(config, endpoint);
                let _lease = crate::backend::lifecycle::SessionLease::acquire(endpoint, lifecycle, false)?;
                let client = crate::backend::openrgb::Client::connect(endpoint)?;
                if device.is_some() {
                    let target = hardware.target(config, device)?;
                    client.resolve(&target)?;
                    Ok::<_, String>("target_validated")
                } else {
                    Ok("discovered")
                }
            })();
            match result {
                Ok(state) => check.state = state,
                Err(error) => {
                    check.state = "error";
                    check.error = Some(error);
                }
            }
        }
    }
    inspection.finish(
        Command::Doctor,
        json,
        no_color,
        unsupported,
        prerequisite_missing,
        check,
    )
}
