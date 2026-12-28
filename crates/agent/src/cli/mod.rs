mod args;
mod commands;
mod help;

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

    match action {
        Action::Version => {
            println!("notify-light {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Action::Help(command) => {
            help::print_help(&invocation, command);
            ExitCode::SUCCESS
        }
        Action::Status => commands::status::run(config, json, no_color),
        Action::Doctor => commands::doctor::run(config, json, no_color),
        Action::Preview(preview) => commands::preview::run(preview, json),
    }
}
