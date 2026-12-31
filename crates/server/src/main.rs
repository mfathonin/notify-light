mod config;
mod ingress;
mod producers;
mod runtime;
mod state_delivery;

use std::{env, path::PathBuf, process::ExitCode};

const USAGE: &str = "Usage: notify-light-server --config PATH\n\nRun the foreground HTTP server with an explicit TOML configuration.";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let first = args.next();
    let second = args.next();
    let path = match (
        first.as_deref().and_then(|arg| arg.to_str()),
        second,
        args.next(),
    ) {
        (Some("-h" | "--help"), None, None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        (Some("-v" | "--version"), None, None) => {
            println!("notify-light-server {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        (Some("-c" | "--config"), Some(path), None) => PathBuf::from(path),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };

    let config = match config::Config::load(&path) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("notify-light-server: config {path:?}: {error}");
            return ExitCode::from(3);
        }
    };

    match runtime::run(config).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("notify-light-server: {error}");
            ExitCode::FAILURE
        }
    }
}
