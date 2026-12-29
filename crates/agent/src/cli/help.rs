use super::args::Command;
use notify_light_core::config::DEFAULT_CONFIG_PATH;

pub fn print_help(invocation: &str, command: Option<Command>) {
    match command {
        Some(Command::Preview) => {
            println!(
                "Render the reference ring; hardware writes require explicit --apply.\n\nUsage: {invocation} preview (--idle | --progress <PERCENT>) [OPTIONS]\n\nOptions:\n  --idle                 Render the normal base color\n  --progress <PERCENT>   Determinate progress from 0 to 100\n  --direction <VALUE>    forward (default) or reverse\n  --apply                Submit frame to OpenRGB (requires --device and --zone)\n  --device <INDEX>       Explicit controller index\n  --zone <INDEX>         Explicit linear 15-LED zone\n  --endpoint <IP:PORT>   Loopback SDK endpoint [127.0.0.1:6742]\n  --json                 Output simulation as JSON\n  -h, --help             Print help"
            );
            return;
        }
        Some(Command::Devices) => {
            println!("Discover OpenRGB controllers without changing LEDs.\n\nUsage: {invocation} devices [--endpoint IP:PORT] [--json]");
            return;
        }
        Some(Command::Test) => {
            println!("Identify reference-ring LEDs; restores idle when done.\n\nUsage: {invocation} test --device INDEX --zone INDEX [OPTIONS]\n\nOptions:\n  --led INDEX          Test one LED for one second (0–14)\n  --brightness PERCENT Red intensity (1–100, default 25)\n  --direction VALUE    forward or reverse navigation\n  --endpoint IP:PORT   Loopback SDK endpoint [127.0.0.1:6742]\n  -h, --help           Print help");
            return;
        }
        Some(Command::Benchmark) => {
            println!("Measure bounded SDK frame submission; restores idle when done.\n\nUsage: {invocation} benchmark --device INDEX --zone INDEX [OPTIONS]\n\nOptions:\n  --frames COUNT       2–600 frames [default 100]\n  --fps FPS            1–30 FPS [default 15]\n  --direction VALUE    forward or reverse\n  --endpoint IP:PORT   Loopback SDK endpoint [127.0.0.1:6742]\n  -h, --help           Print help");
            return;
        }
        Some(Command::Status) => println!(
            "Inspect local configuration availability and agent foundation status.\n\nUsage: {invocation} status [OPTIONS]\n\nOptions:"
        ),
        Some(Command::Doctor) => println!(
            "Check the host target and optional OpenRGB executable without probing hardware.\n\nUsage: {invocation} doctor [OPTIONS]\n\nOptions:"
        ),
        None => println!(
            "notify-light {}\nPower-aware visual notifications for infrastructure.\n\nUsage: {invocation} [OPTIONS] [COMMAND]\n\nCommands:\n  status   Inspect local agent foundation status\n  doctor   Check host and prerequisites\n  preview  Render the reference ring (simulation by default)\n  devices  Discover OpenRGB controllers and zones\n  test     Identify physical LEDs on a selected ring\n  benchmark Measure SDK frame submission\n  help     Show command help\n\nOptions:",
            crate::build_info::version()
        ),
    }

    println!(
        "  -c, --config <PATH>  Configuration path [default: {DEFAULT_CONFIG_PATH}]\n  --json               Output report as JSON\n  --no-color           Disable terminal colors\n  -v, --version        Print version\n  -h, --help           Print help"
    );
}
