use crate::backend::openrgb::{Client, Selector, Target};
use notify_light_core::{
    config::{
        Config, ConfigLocation, Device, Result, DEFAULT_BACKEND_ID, DEFAULT_DEVICE_ID,
        DEFAULT_LAYOUT_ID, DEFAULT_PRESET_ID, EDITOR_SCHEMA_URL,
    },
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
            "interactive init requires a terminal; use --offline for unattended setup".into(),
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
        color_correction: Default::default(),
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
        .get_mut(DEFAULT_BACKEND_ID)
        .expect("template backend")
        .endpoint = endpoint;
    config.devices.insert(
        DEFAULT_DEVICE_ID.into(),
        Device {
            backend: DEFAULT_BACKEND_ID.into(),
            layout: DEFAULT_LAYOUT_ID.into(),
            preset: DEFAULT_PRESET_ID.into(),
            controller: dev.name.clone(),
            serial,
            zone: zone.name.clone(),
            color_correction: Default::default(),
        },
    );
    config.defaults.target = Some(DEFAULT_DEVICE_ID.into());
    Ok(())
}

fn write_new(path: &Path, content: &str, dry_run: bool) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(_) => return Err(format!("refusing to overwrite existing path {:?}", path)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(format!("cannot inspect {:?}: {e}", path)),
    }
    if dry_run {
        println!("\n--- {:?} ---\n{content}", path);
        println!("Dry run; no configuration written.");
        return Ok(());
    }

    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("cannot create configuration directory: {e}; choose --config PATH or run with appropriate privileges"))?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut handle = options
        .open(path)
        .map_err(|e| format!("cannot create {:?}: {e}", path))?;
    let result = handle
        .write_all(content.as_bytes())
        .and_then(|()| handle.sync_all());
    drop(handle);
    if let Err(error) = result {
        if let Err(e) = fs::remove_file(path) {
            eprintln!("warning: could not clean up {:?}: {e}", path);
        }
        return Err(format!("cannot write configuration {:?}: {error}", path));
    }
    Ok(())
}

pub(in crate::cli) fn run(path: Option<PathBuf>, offline: bool, dry_run: bool) -> ExitCode {
    let result = (|| {
        let location = ConfigLocation::resolve(path);
        let mut config = Config::template();
        if !offline {
            choose(&mut config)?;
        }
        config.validate()?;
        // Keep schema_version as the first property, after the editor directive.
        let content = toml::to_string_pretty(&config).map_err(|e| e.to_string())?;
        let content = format!("#:schema {EDITOR_SCHEMA_URL}\n{content}");
        if !offline
            && !dry_run
            && !prompt(&format!(
                "Write configuration to {:?}? [y/N]: ",
                location.path
            ))?
            .eq_ignore_ascii_case("y")
        {
            return Err("initialization cancelled".into());
        }
        write_new(&location.path, &content, dry_run)?;
        if !dry_run {
            println!("Configuration created · {:?}", location.path);
            if offline {
                println!(
                    "Note: no hardware target selected.\n\
                     Use --device INDEX and --zone INDEX for hardware commands, or configure a default target."
                );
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
