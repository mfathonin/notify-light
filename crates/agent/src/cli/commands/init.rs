use crate::backend::openrgb::{Client, Selector, Target};
use notify_light_core::{
    config::{Config, ConfigLocation, Device, Result, DEFAULT_ID},
    ring::LED_COUNT,
};
use std::{
    fs::{self, OpenOptions},
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

fn prompt(message: &str) -> Result<String> {
    print!("{message}");
    io::stdout().flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    if io::stdin()
        .read_line(&mut line)
        .map_err(|e| e.to_string())?
        == 0
    {
        return Err("initialization cancelled".into());
    }
    Ok(line.trim().to_owned())
}

fn choose(config: &mut Config) -> Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(
            "interactive init requires a terminal; use --defaults for unattended setup".into(),
        );
    }
    let endpoint = config.endpoint(None);
    let answer = prompt(&format!("OpenRGB loopback endpoint [{endpoint}]: "))?;
    let endpoint = if answer.is_empty() {
        endpoint
    } else {
        answer.parse().map_err(|_| "invalid endpoint")?
    };
    if !endpoint.ip().is_loopback() || endpoint.port() == 0 {
        return Err("endpoint must be loopback with nonzero port".into());
    }
    let client = Client::connect(endpoint)?;
    let mut candidates = Vec::new();
    println!("\nChoose a reference-ring zone:");
    for (i, dev) in client.devices.iter().enumerate() {
        for (j, zone) in dev.zones.iter().enumerate() {
            if zone.kind == 1 && zone.leds == LED_COUNT as u32 {
                println!(
                    "  {}. {:?} / {:?}",
                    candidates.len() + 1,
                    dev.name,
                    zone.name
                );
                candidates.push((i, j));
            }
        }
    }
    if candidates.is_empty() {
        return Err("no linear 15-LED zone found; configure OpenRGB first".into());
    }
    let selection = prompt("Selection (or q to cancel): ")?;
    let index = selection
        .parse::<usize>()
        .ok()
        .and_then(|n| n.checked_sub(1))
        .ok_or("initialization cancelled or invalid selection")?;
    let &(i, j) = candidates.get(index).ok_or("invalid zone selection")?;
    let dev = &client.devices[i];
    let zone = &dev.zones[j];
    let serial = (!dev.serial.trim().is_empty()).then(|| dev.serial.clone());
    let target = Target {
        endpoint,
        device: Selector::Name(dev.name.clone()),
        serial: serial.clone(),
        zone: Selector::Name(zone.name.clone()),
    };
    // Reject ambiguous identities even when the user selected an index.
    client.identify(&target)?;
    if !dev
        .active_mode()
        .is_some_and(|mode| mode.eq_ignore_ascii_case("direct"))
    {
        println!("Note: set the controller to Direct mode in OpenRGB before applying frames.");
    }
    config
        .backends
        .get_mut(DEFAULT_ID)
        .expect("template backend")
        .endpoint = endpoint;
    config.devices.insert(
        DEFAULT_ID.into(),
        Device {
            backend: DEFAULT_ID.into(),
            layout: DEFAULT_ID.into(),
            preset: DEFAULT_ID.into(),
            controller: dev.name.clone(),
            serial,
            zone: zone.name.clone(),
        },
    );
    config.defaults.target = Some(DEFAULT_ID.into());
    Ok(())
}

fn serialize(config: &Config, modular: bool) -> Result<Vec<(String, String)>> {
    let mut root = toml::Table::try_from(config).map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    if modular {
        let mut includes = Vec::new();
        for section in ["backends", "layouts", "presets", "devices"] {
            if let Some(value) = root.remove(section) {
                let name = format!("{section}.toml");
                let fragment = toml::Table::from_iter([(section.to_owned(), value)]);
                files.push((
                    name.clone(),
                    toml::to_string_pretty(&fragment).map_err(|e| e.to_string())?,
                ));
                includes.push(toml::Value::String(name));
            }
        }
        root.insert("include".into(), toml::Value::Array(includes));
    }
    files.push((
        String::new(),
        toml::to_string_pretty(&root).map_err(|e| e.to_string())?,
    ));
    Ok(files)
}

fn write_new(path: &Path, files: Vec<(String, String)>, dry_run: bool) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let files: Vec<_> = files
        .into_iter()
        .map(|(name, content)| {
            (
                if name.is_empty() {
                    path.to_path_buf()
                } else {
                    parent.join(name)
                },
                content,
            )
        })
        .collect();
    let mut destinations = std::collections::BTreeSet::new();
    for (file, _) in &files {
        if !destinations.insert(file) {
            return Err("configuration filename conflicts with a fragment".into());
        }
        match fs::symlink_metadata(file) {
            Ok(_) => return Err(format!("refusing to overwrite existing path {:?}", file)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(format!("cannot inspect {:?}: {e}", file)),
        }
    }
    if dry_run {
        for (file, content) in files {
            println!("\n--- {:?} ---\n{content}", file);
        }
        println!("Dry run; no configuration written.");
        return Ok(());
    }
    fs::create_dir_all(parent).map_err(|e| format!("cannot create configuration directory: {e}; choose --config PATH or run with appropriate privileges"))?;
    let mut created = Vec::new();
    let result = (|| {
        for (file, content) in files {
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut handle = options
                .open(&file)
                .map_err(|e| format!("cannot create {:?}: {e}", file))?;
            created.push(file);
            handle
                .write_all(content.as_bytes())
                .and_then(|()| handle.sync_all())
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    })();
    if result.is_err() {
        for file in created.iter().rev() {
            if let Err(e) = fs::remove_file(file) {
                eprintln!("warning: could not clean up {:?}: {e}", file);
            }
        }
    }
    result
}

pub(in crate::cli) fn run(
    path: Option<PathBuf>,
    defaults: bool,
    modular: bool,
    dry_run: bool,
) -> ExitCode {
    let result = (|| {
        let location = ConfigLocation::resolve(path);
        let mut config = Config::template();
        if !defaults {
            choose(&mut config)?;
        }
        config.validate()?;
        let files = serialize(&config, modular)?;
        if !defaults
            && !dry_run
            && !prompt(&format!(
                "Write configuration to {:?}? [y/N]: ",
                location.path
            ))?
            .eq_ignore_ascii_case("y")
        {
            return Err("initialization cancelled".into());
        }
        write_new(&location.path, files, dry_run)?;
        if !dry_run {
            println!("Configuration created · {:?}", location.path);
            if defaults {
                println!("No hardware target selected. Edit the devices/defaults tables before applying a frame.");
            }
            println!("Next: nlight config validate -c {:?}", location.path);
        }
        Ok::<_, String>(())
    })();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(3)
        }
    }
}
