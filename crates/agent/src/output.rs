pub mod hardware;
pub mod preview;

use crate::cli::Command;
use notify_light_core::{
    config::{ConfigLocation, ConfigState},
    diagnostics::HostInfo,
};
use std::{
    fmt::Write,
    io::{self, IsTerminal},
};

pub fn print_report(
    command: Command,
    config: &ConfigLocation,
    state: ConfigState,
    host: &HostInfo,
    result: &str,
    validated: bool,
    target_configured: bool,
    hardware: &str,
    json: bool,
    no_color: bool,
) {
    let doctor = command == Command::Doctor;
    let backend = if host.openrgb_on_path {
        "found_on_path"
    } else {
        "not_found_on_path"
    };

    if json {
        let mut report = format!(
            "{{\"schema_version\":1,\"command\":\"{}\",\"result\":\"{}\",\"version\":\"{}\",\"runtime\":\"not_implemented\",\"hardware\":\"{hardware}\",\"config\":{{\"path\":{},\"state\":\"{}\",\"content_validated\":{validated},\"target_configured\":{target_configured}}}",
            command.name(), result, crate::build_info::version(),
            json_string(&config.path.to_string_lossy()), state.as_str()
        );
        if doctor {
            write!(
                report,
                ",\"host\":{{\"os\":{},\"arch\":{},\"release_target\":{}}},\"openrgb\":\"{}\"",
                json_string(host.os),
                json_string(host.arch),
                host.supported_target(),
                backend
            )
            .expect("writing to String cannot fail");
        }
        report.push('}');
        println!("{report}");
        return;
    }

    let color = !no_color
        && io::stdout().is_terminal()
        && std::env::var_os("NO_COLOR").is_none()
        && std::env::var_os("TERM").as_deref() != Some(std::ffi::OsStr::new("dumb"));

    println!(
        "notify-light {} {}",
        crate::build_info::version(),
        command.name()
    );
    let tag = match result {
        "ok" => ("OK", "32"),
        "warning" => ("WARN", "33"),
        _ => ("ERROR", "31"),
    };
    if color {
        println!("Result        \x1b[{}m{}\x1b[0m", tag.1, tag.0);
    } else {
        println!("Result        {}", tag.0);
    }
    // Debug formatting quotes paths and escapes control characters in terminal output.
    println!("Config        {:?}", config.path);
    println!("Availability  {}", state.as_str());
    println!(
        "Validation    {}",
        if validated {
            "Valid"
        } else if state == ConfigState::Readable {
            "Invalid"
        } else {
            "Not checked"
        }
    );
    println!("Agent daemon  Not implemented");
    println!(
        "Default target {}",
        if target_configured {
            "Configured"
        } else {
            "Not configured"
        }
    );
    println!("Hardware      {}", hardware.replace('_', " "));
    if doctor {
        println!("Host          {} / {}", host.os, host.arch);
        println!(
            "Release target {}",
            if host.supported_target() {
                "supported"
            } else {
                "unsupported"
            }
        );
        println!("OpenRGB       {backend} (optional at this stage)");
    }
    if hardware == "not_checked" {
        println!("No hardware was accessed.");
    } else {
        println!("Read-only SDK inspection; no LED updates sent.");
    }
    if state == ConfigState::Missing {
        println!("Next: nlight init (or nlight init --offline)");
    }
}

pub(crate) fn json_string(value: &str) -> String {
    let mut escaped = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            c if c < '\u{20}' => {
                write!(escaped, "\\u{:04x}", c as u32).expect("writing to String cannot fail");
            }
            c => escaped.push(c),
        }
    }
    escaped.push('"');
    escaped
}
