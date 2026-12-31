use crate::producers::ProducerConfig;
use serde::Deserialize;
use std::{
    error::Error,
    fs::{self, File},
    io::{self, Read},
    net::SocketAddr,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

const MAX_CONFIG_BYTES: u64 = 16 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Config {
    pub(super) listen: SocketAddr,
    pub(super) database: PathBuf,
    #[serde(default)]
    pub(super) producers: Vec<ProducerConfig>,
    #[serde(default)]
    pub(super) devices: Vec<crate::state_delivery::DeviceConfig>,
}

impl Config {
    pub(super) fn load(path: &Path) -> Result<Self, Box<dyn Error>> {
        if !fs::metadata(path)?.is_file() {
            return Err("configuration must be a regular file".into());
        }
        let mut source = String::new();
        File::open(path)?
            .take(MAX_CONFIG_BYTES + 1)
            .read_to_string(&mut source)?;
        if source.len() as u64 > MAX_CONFIG_BYTES {
            return Err("configuration exceeds 16 KiB".into());
        }

        let config: Self = toml::from_str(&source)
            .map_err(|_| "invalid TOML or unsupported configuration field")?;
        if !config.listen.ip().is_loopback() {
            return Err("listen must use a loopback IP address".into());
        }
        if !config.database.is_absolute() || config.database.file_name().is_none() {
            return Err("database must be an absolute file path".into());
        }
        let directory = config
            .database
            .parent()
            .expect("absolute file path has a parent");
        let metadata = fs::metadata(directory)?;
        if !metadata.is_dir() || metadata.permissions().mode() & 0o077 != 0 {
            return Err("database parent must be a private directory (mode 0700)".into());
        }
        match fs::symlink_metadata(&config.database) {
            Ok(metadata) if !metadata.is_file() => {
                return Err("database must be a regular file".into());
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        Ok(config)
    }
}
