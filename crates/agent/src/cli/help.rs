use super::args::Command;
use notify_light_core::config::DEFAULT_CONFIG_PATH;

pub fn print_help(invocation: &str, command: Option<Command>) {
    if let Some(command) = command {
        let description = match command {
            Command::Status => "Inspect local configuration availability and agent foundation status.",
            Command::Doctor => "Check the host target and optional OpenRGB executable without probing hardware.",
        };
        println!("{description}\n\nUsage: {invocation} {} [OPTIONS]\n\nOptions:", command.name());
    } else {
        println!(
            "notify-light {}\nPower-aware visual notifications for infrastructure.\n\nUsage: {invocation} [OPTIONS] [COMMAND]\n\nCommands:\n  status   Inspect local agent foundation status\n  doctor   Check host and prerequisites\n  help     Show command help\n\nOptions:",
            env!("CARGO_PKG_VERSION")
        );
    }

    println!(
        "  -c, --config <PATH>  Configuration path [default: {DEFAULT_CONFIG_PATH}]\n  --json               Output inspection report as JSON\n  --no-color           Disable terminal colors\n  -v, --version        Print version\n  -h, --help           Print help"
    );
}
