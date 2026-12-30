use crate::{
    backend::lifecycle::{self, Operation},
    output::json_string,
};
use notify_light_core::config::{Config, IdlePolicy, Management, Result};
use std::{path::PathBuf, process::ExitCode};

fn selected<'a>(
    config: &'a Config,
    id: Option<&'a str>,
) -> Result<(&'a str, &'a notify_light_core::config::Backend)> {
    let id = match id {
        Some(id) => id,
        None => {
            if let Some(device) = config.device(None)? {
                &device.backend
            } else if config.backends.contains_key("openrgb") {
                "openrgb"
            } else if config.backends.len() == 1 {
                config.backends.keys().next().expect("one backend")
            } else {
                return Err("select a backend identifier; run nlight backend list".into());
            }
        }
    };
    config
        .backends
        .get(id)
        .map(|backend| (id, backend))
        .ok_or_else(|| "unknown configured backend".into())
}

fn labels(backend: &notify_light_core::config::Backend) -> (&'static str, &'static str) {
    let management = match backend.lifecycle.management {
        Management::External => "external",
        Management::Unmanaged => "unmanaged",
    };
    let policy = match backend.lifecycle.idle_policy {
        IdlePolicy::Retain => "retain",
        IdlePolicy::Suspend => "suspend",
    };
    (management, policy)
}

pub(in crate::cli) fn run(
    path: Option<PathBuf>,
    operation: Operation,
    id: Option<String>,
    json: bool,
) -> ExitCode {
    let config = match super::configuration::read(path) {
        Ok(config) => config,
        Err(error) => return failure(error, json, 3),
    };
    if operation == Operation::List {
        if json {
            let entries = config.backends.iter().map(|(id, backend)| {
                let (management, policy) = labels(backend);
                format!("{{\"id\":{},\"endpoint\":\"{}\",\"management\":\"{management}\",\"idle_policy\":\"{policy}\"}}", json_string(id), backend.endpoint)
            }).collect::<Vec<_>>().join(",");
            println!("{{\"schema_version\":1,\"backends\":[{entries}]}}");
        } else {
            println!("Configured backends\n");
            for (id, backend) in &config.backends {
                let (management, policy) = labels(backend);
                println!("{id:?}  {}  {management} / {policy}", backend.endpoint);
            }
        }
        return ExitCode::SUCCESS;
    }
    let (id, backend) = match selected(&config, id.as_deref()) {
        Ok(selected) => selected,
        Err(error) => return failure(error, json, 3),
    };
    if operation == Operation::Status {
        let (management, policy) = labels(backend);
        match lifecycle::status(backend.endpoint) {
            Ok(report) => {
                let state = match report.state { 'T' => "suspended", 'D' => "blocked", _ => "running" };
                let session = if report.busy { "busy" } else { "free" };
                let activity = if report.sdk_activity { "present" } else { "none observed" };
                if json {
                    println!("{{\"schema_version\":1,\"backend\":{},\"endpoint\":\"{}\",\"management\":\"{management}\",\"idle_policy\":\"{policy}\",\"pid\":{},\"process_state\":\"{}\",\"state\":\"{state}\",\"session_lock\":\"{session}\",\"sdk_activity\":{},\"sdk_probed\":false}}", json_string(id), backend.endpoint, report.pid, report.state, report.sdk_activity);
                } else {
                    println!("OpenRGB backend {id:?}\n\nProcess\n  PID         {}\n  State       {state} ({})\n  Endpoint    {}\n\nLifecycle\n  Management  {management}\n  Idle policy {policy}\n  Session     {session}\n  TCP activity {activity}\n\nSDK not probed. No process state or LED changes made.", report.pid, report.state, backend.endpoint);
                }
                ExitCode::SUCCESS
            }
            Err(error) => failure(error, json, 5),
        }
    } else {
        match lifecycle::control(backend.endpoint, backend.lifecycle, operation) {
            Ok(()) => {
                println!("OpenRGB backend {id:?}: {}", if operation == Operation::Suspend { "suspended" } else { "resumed" });
                ExitCode::SUCCESS
            }
            Err(error) => failure(error, false, 5),
        }
    }
}

fn failure(error: String, json: bool, code: u8) -> ExitCode {
    if json {
        println!("{{\"schema_version\":1,\"state\":\"unavailable\",\"error\":{},\"sdk_probed\":false}}", json_string(&error));
    }
    eprintln!("error: {error}");
    ExitCode::from(code)
}
