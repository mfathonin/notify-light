use super::args::Command;
use notify_light_core::config::DEFAULT_CONFIG_PATH;

pub fn print_help(invocation: &str, command: Option<Command>) {
    match command {
        Some(Command::Backend) => {
            println!("Inspect or explicitly control a configured backend.\n\nUsage: {invocation} backend <list|status|suspend|resume> [ID] [OPTIONS]\n\nCommands:\n  list       List configured backends\n  status     Inspect process and session state without connecting to SDK\n  suspend    Suspend an opted-in external process when idle\n  resume     Resume an opted-in external process\n\nOptions:\n  -c, --config PATH  Configuration file\n  --json             Output list/status report as JSON\n  -h, --help         Print help");
            return;
        }
        Some(Command::Init) => {
            println!("Initialize local agent configuration without changing LEDs.\n\nBy default, discover hardware interactively and select a target.\n\nUsage: {invocation} init [OPTIONS]\n\nOptions:\n  --offline          Skip discovery and prompts; generate an unbound configuration\n  --dry-run          Show configuration without writing\n  -c, --config PATH  Configuration destination [default: {DEFAULT_CONFIG_PATH}]\n  -h, --help         Print help\n\nExamples:\n  {invocation} init\n  {invocation} init --offline\n  {invocation} init --offline --dry-run");
            return;
        }
        Some(Command::Config) => {
            println!("Validate configuration offline or export an embedded editor schema.\n\nUsage:\n  {invocation} config validate [-c PATH] [--json] [--no-color]\n  {invocation} config schema [root|fragment|backends|layouts|presets|devices]\n\nSchema output is JSON, matching this executable, without network access.");
            return;
        }
        Some(Command::Preview) => {
            println!(
                "Render the reference ring; hardware writes require explicit --apply.\n\nUsage: {invocation} preview (--idle | --progress <PERCENT> | --complete) [OPTIONS]\n\nOptions:\n  --idle                 Render the normal base color\n  --progress <PERCENT>   Determinate progress from 0 to 100\n  --complete             Preview completion breaths and return to idle\n  --direction <VALUE>    forward or reverse (overrides config)\n  --apply                Submit frame or completion effect to OpenRGB (uses configured target or explicit indices)\n  --device <INDEX>       Explicit controller index\n  --zone <INDEX>         Explicit linear 15-LED zone\n  --endpoint <IP:PORT>   Loopback SDK endpoint [127.0.0.1:6742]\n  --target ID            Select configured logical device\n  -c, --config PATH      Alternate configuration\n  --json                 Output simulation as JSON\n  -h, --help             Print help"
            );
            return;
        }
        Some(Command::Devices) => {
            println!("Discover OpenRGB controllers without changing LEDs.\n\nUsage: {invocation} devices [--endpoint IP:PORT] [--target ID] [-c PATH] [--json]");
            return;
        }
        Some(Command::Test) => {
            println!("Identify reference-ring LEDs; restores idle when done.\n\nUsage: {invocation} test [OPTIONS]\n\nOptions:\n  --led INDEX          Test one LED for one second (0–14)\n  --brightness PERCENT Red intensity (1–100, default 25)\n  --direction VALUE    forward or reverse navigation\n  --endpoint IP:PORT   Loopback SDK endpoint [127.0.0.1:6742]\n  --target ID          Select configured logical device\n  --device INDEX       Override controller index\n  --zone INDEX         Override zone index\n  -c, --config PATH    Alternate configuration\n  -h, --help           Print help");
            return;
        }
        Some(Command::Benchmark) => {
            println!("Measure bounded SDK frame submission; restores idle when done.\n\nUsage: {invocation} benchmark [OPTIONS]\n\nOptions:\n  --frames COUNT       2–600 frames [default 100]\n  --fps FPS            1–30 FPS [default 20]\n  --direction VALUE    forward or reverse\n  --endpoint IP:PORT   Loopback SDK endpoint [127.0.0.1:6742]\n  --target ID          Select configured logical device\n  --device INDEX       Override controller index\n  --zone INDEX         Override zone index\n  -c, --config PATH    Alternate configuration\n  -h, --help           Print help");
            return;
        }
        Some(Command::Agent) => {
            println!("Run the foreground agent from local input or a loopback server. Hardware writes require explicit --apply.\n\nUsage: {invocation} agent [OPTIONS]\n\nInput lines:\n  progress PERCENT   Render determinate progress\n  complete           Run the configured completion effect\n  idle               Restore the configured idle frame\n  quit               End the foreground agent\n\nOptions:\n  --server IP:PORT       Follow enrolled state over loopback\n  --token-file PATH      Absolute path to the private device token; required with --server\n  --apply                Submit event frames to OpenRGB\n  --device INDEX         Explicit controller index\n  --zone INDEX           Explicit linear 15-LED zone\n  --endpoint IP:PORT     Loopback SDK endpoint [127.0.0.1:6742]\n  --target ID            Select configured logical device\n  -c, --config PATH      Alternate configuration\n  -h, --help             Print help");
            return;
        }
        Some(Command::Status) => println!(
            "Inspect local configuration availability and agent foundation status.\n\nUsage: {invocation} status [OPTIONS]\n\nOptions:"
        ),
        Some(Command::Doctor) => println!(
            "Check host and configuration; hardware probing is opt-in.\n\nUsage: {invocation} doctor [OPTIONS]\n\nOptions:\n  --hardware           Read-only SDK discovery and target validation\n  --target ID          Select target with --hardware\n  --endpoint IP:PORT   Override SDK endpoint with --hardware"
        ),
        None => println!(
            "notify-light {}\nPower-aware visual notifications for infrastructure.\n\nUsage: {invocation} [OPTIONS] [COMMAND]\n\nCommands:\n  init     Create local configuration\n  config   Validate configuration or export editor schema\n  status   Inspect local agent foundation status\n  doctor   Check host and prerequisites\n  preview  Render the reference ring (simulation by default)\n  devices  Discover OpenRGB controllers and zones\n  backend  Inspect or control configured backends\n  test     Identify physical LEDs on a selected ring\n  benchmark Measure SDK frame submission\n  agent    Run the local foreground event agent\n  help     Show command help\n\nOptions:",
            crate::build_info::version()
        ),
    }

    println!(
        "  -c, --config <PATH>  Configuration path [default: {DEFAULT_CONFIG_PATH}]\n  --json               Output report as JSON\n  --no-color           Disable terminal colors\n  -v, --version        Print version\n  -h, --help           Print help"
    );
}
