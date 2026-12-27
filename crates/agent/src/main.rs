mod cli;
mod output;

use notify_light_core::{
    config::{ConfigLocation, ConfigState},
    diagnostics::HostInfo,
};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args = match cli::parse(std::env::args_os()) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("error: {error}\nRun notify-light --help for usage.");
            return ExitCode::from(2);
        }
    };

    match args.action {
        cli::Action::Version => {
            println!("notify-light {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        cli::Action::Help(command) => {
            cli::print_help(&args.invocation, command);
            ExitCode::SUCCESS
        }
        cli::Action::Inspect(command) => {
            let config = ConfigLocation::resolve(args.config);
            let state = config.inspect();
            let host = HostInfo::collect();
            let invalid = config.invalid(state);
            let unsupported = command == cli::Command::Doctor && !host.supported_target();

            let exit = if invalid {
                3
            } else if unsupported {
                4
            } else {
                0
            };

            output::print_report(command, &config, state, &host, args.json, args.no_color);
            if invalid {
                if state == ConfigState::Missing {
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
}
