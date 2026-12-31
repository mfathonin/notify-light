use crate::cli::{hardware_args::HardwareArgs, Command};
use notify_light_core::{
    config::{self, Config, ConfigLocation, ConfigState},
    ring::{Direction, Progress, RingState},
};
use std::{path::PathBuf, process::ExitCode};

/// A missing implicit path retains the prototype's offline defaults; invalid
/// or explicitly selected files never silently fall back.
pub(super) fn read(path: Option<PathBuf>) -> config::Result<Config> {
    let location = ConfigLocation::resolve(path);
    if location.inspect() == ConfigState::Missing && !location.explicit {
        return Ok(Config::template());
    }
    config::load(&location.path)
}

pub(in crate::cli) fn run(
    command: Command,
    hardware: HardwareArgs,
    direction: Option<Direction>,
    progress: Option<Progress>,
    complete: bool,
    path: Option<PathBuf>,
    json: bool,
) -> ExitCode {
    let prepared = (|| {
        let config = read(path)?;
        let device = config.device(hardware.target_id.as_deref())?;
        let mut render = config.rendering(device)?;
        if let Some(direction) = direction {
            render.direction = direction;
        }
        let endpoint = hardware.endpoint(&config, device);
        let target = if matches!(command, Command::Test | Command::Benchmark) || hardware.apply {
            Some(hardware.target(&config, device).map_err(str::to_owned)?)
        } else {
            None
        };
        let lifecycle = crate::backend::lifecycle::policy(&config, endpoint);
        Ok::<_, String>((render, endpoint, target, lifecycle))
    })();
    let (render, endpoint, target, lifecycle) = match prepared {
        Ok(value) => value,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(3);
        }
    };
    use super::{hardware as commands, preview};
    match command {
        Command::Devices => commands::devices(endpoint, json, lifecycle),
        Command::Preview if complete => match target {
            Some(target) => commands::complete(target, render, lifecycle),
            None => preview::completion(render, json),
        },
        Command::Preview => {
            let state = progress.map_or(RingState::Idle, |p| {
                RingState::Progress(p, render.direction)
            });
            match target {
                Some(target) => commands::apply(state, target, render.style, lifecycle),
                None => preview::run(state, render.style, json),
            }
        }
        Command::Test => commands::test(hardware.test(target.expect("prepared target"), render), lifecycle),
        Command::Benchmark => {
            commands::benchmark(hardware.benchmark(target.expect("prepared target"), render), lifecycle)
        }
        Command::Agent => match hardware.server.zip(hardware.token_file) {
            Some((server, token)) => commands::remote_agent(server, &token, target, render, lifecycle),
            None => commands::agent(target, render, lifecycle),
        },
        _ => unreachable!("not a hardware command"),
    }
}
