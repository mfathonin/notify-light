use super::args::Command;
use notify_light_core::config::DEFAULT_CONFIG_PATH;

pub fn print_help(invocation: &str, command: Option<Command>) {
    match command {
        Some(Command::Preview) => {
            println!(
                "Render the reference ring without accessing hardware.\n\nUsage: {invocation} preview (--idle | --progress <PERCENT>) [OPTIONS]\n\nOptions:\n  --idle                 Render the normal base color\n  --progress <PERCENT>   Determinate progress from 0 to 100\n  --direction <VALUE>    forward (default) or reverse\n  --json                 Output frame as JSON\n  -h, --help             Print help"
            );
            return;
        }
        Some(Command::Status) => println!(
            "Inspect local configuration availability and agent foundation status.\n\nUsage: {invocation} status [OPTIONS]\n\nOptions:"
        ),
        Some(Command::Doctor) => println!(
            "Check the host target and optional OpenRGB executable without probing hardware.\n\nUsage: {invocation} doctor [OPTIONS]\n\nOptions:"
        ),
        None => println!(
            "notify-light {}\nPower-aware visual notifications for infrastructure.\n\nUsage: {invocation} [OPTIONS] [COMMAND]\n\nCommands:\n  status   Inspect local agent foundation status\n  doctor   Check host and prerequisites\n  preview  Render the reference ring (simulation only)\n  help     Show command help\n\nOptions:",
            crate::build_info::version()
        ),
    }

    println!(
        "  -c, --config <PATH>  Configuration path [default: {DEFAULT_CONFIG_PATH}]\n  --json               Output report as JSON\n  --no-color           Disable terminal colors\n  -v, --version        Print version\n  -h, --help           Print help"
    );
}
