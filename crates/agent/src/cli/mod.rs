mod args;
mod commands;
mod help;
mod hardware_args;

pub(crate) use args::Command;

use args::{Action, Args};
use std::{ffi::OsString, process::ExitCode};

pub fn run(input: impl Iterator<Item = OsString>) -> ExitCode {
    let Args {
        invocation,
        action,
        config,
        json,
        no_color,
    } = match args::parse(input) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("error: {error}\nRun notify-light --help for usage.");
            return ExitCode::from(2);
        }
    };

    if !json && !matches!(&action, Action::Version) {
        crate::build_info::warn_if_preview();
    }
    match action {
        Action::Version => {
            println!("notify-light {}", crate::build_info::version());
            ExitCode::SUCCESS
        }
        Action::Help(command) => {
            help::print_help(&invocation, command);
            ExitCode::SUCCESS
        }
        Action::Status => commands::status::run(config, json, no_color),
        Action::Doctor => commands::doctor::run(config, json, no_color),
        Action::Preview(preview) => commands::preview::run(preview, json),
        Action::Apply(state, target) => commands::hardware::apply(state, target),
        Action::Devices(endpoint) => commands::hardware::devices(endpoint, json),
        Action::Test(options) => commands::hardware::test(options),
        Action::Benchmark(options) => commands::hardware::benchmark(options),
    }
}
