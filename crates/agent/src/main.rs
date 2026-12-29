mod backend;
mod build_info;
mod cli;
mod output;

use std::process::ExitCode;

fn main() -> ExitCode {
    cli::run(std::env::args_os())
}
