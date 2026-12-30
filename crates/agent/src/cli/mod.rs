mod args;
mod commands;
mod hardware_args;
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

    if !json && !matches!(&action, Action::Version | Action::ConfigSchema(_)) {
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
        Action::Backend { operation, id } => commands::backend::run(config, operation, id, json),
        Action::ConfigSchema(kind) => commands::editor_schema::run(kind),
        Action::Validate => commands::validate(config, json, no_color),
        Action::Init { offline, dry_run } => commands::init::run(config, offline, dry_run),
        Action::Hardware {
            command: Command::Doctor,
            hardware,
            ..
        } => commands::doctor::probe(config, json, no_color, hardware),
        Action::Hardware {
            command,
            hardware,
            direction,
            progress,
            complete,
        } => commands::configuration::run(command, hardware, direction, progress, complete, config, json),
    }
}
