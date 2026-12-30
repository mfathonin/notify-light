//! Load one root and explicitly listed, sibling-relative TOML fragments.
use super::{Config, Result};
use std::{
    fs::File,
    io::Read,
    path::{Component, Path},
};
use toml::{Table, Value};

const MAX_BYTES: u64 = 256 * 1024;
const MAX_INCLUDES: usize = 16;

fn read(path: &Path) -> Result<Table> {
    if !std::fs::metadata(path)
        .map_err(|e| e.to_string())?
        .is_file()
    {
        return Err("configuration must be a regular file".into());
    }
    let file =
        File::open(path).map_err(|e| format!("cannot open configuration {:?}: {e}", path))?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("configuration must be a regular file".into());
    }
    let mut text = String::new();
    file.take(MAX_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| format!("cannot read configuration: {e}"))?;
    if text.len() as u64 > MAX_BYTES {
        return Err("configuration file exceeds 256 KiB".into());
    }
    // Avoid echoing arbitrary configuration values in parser errors.
    text.parse::<Table>()
        .map_err(|e| format!("invalid TOML in {:?} at byte {:?}", path, e.span()))
}

pub fn load(path: &Path) -> Result<Config> {
    let root = path
        .canonicalize()
        .map_err(|e| format!("cannot resolve configuration: {e}"))?;
    let parent = root
        .parent()
        .ok_or("configuration has no parent directory")?;
    let mut table = read(&root)?;
    let includes = match table.remove("include") {
        None => Vec::new(),
        Some(Value::Array(values)) => values
            .into_iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| "include entries must be strings".to_owned())
            })
            .collect::<Result<Vec<_>>>()?,
        _ => return Err("include must be an array of paths".into()),
    };
    if includes.len() > MAX_INCLUDES {
        return Err("at most 16 configuration fragments are supported".into());
    }
    let mut seen = std::collections::BTreeSet::from([root.clone()]);
    for name in includes {
        let relative = Path::new(&name);
        if relative.as_os_str().is_empty()
            || relative
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err(
                "include paths must be relative and cannot traverse parent directories".into(),
            );
        }
        let path = parent
            .join(relative)
            .canonicalize()
            .map_err(|e| format!("cannot resolve fragment: {e}"))?;
        if !path.starts_with(parent) || !seen.insert(path.clone()) {
            return Err(
                "fragment is outside configuration directory or included more than once".into(),
            );
        }
        for (key, value) in read(&path)? {
            if !matches!(key.as_str(), "backends" | "layouts" | "presets" | "devices") {
                return Err(
                    "fragments may contain only backends, layouts, presets or devices".into(),
                );
            }
            let source = value.as_table().ok_or("fragment section must be a table")?;
            let dest = table
                .entry(key)
                .or_insert_with(|| Value::Table(Table::new()))
                .as_table_mut()
                .ok_or("root section must be a table")?;
            for (id, entry) in source {
                if dest.contains_key(id) {
                    return Err("duplicate configuration identifier across files".into());
                }
                dest.insert(id.clone(), entry.clone());
            }
        }
    }
    let config: Config = Value::Table(table)
        .try_into()
        .map_err(|_| "invalid configuration schema; check required fields and types".to_owned())?;
    config.validate()?;
    Ok(config)
}
