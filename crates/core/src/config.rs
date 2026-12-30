//! Configuration location and read-only availability inspection.
//! Schema, validated loading and configuration location.

mod editor_schema;
mod load;
mod schema;
pub use editor_schema::{EditorSchema, EDITOR_SCHEMA_URL};
pub use load::load;
pub use schema::*;

use std::{
    fs::{self, File},
    io::ErrorKind,
    path::PathBuf,
};

pub const DEFAULT_CONFIG_PATH: &str = "/etc/notify-light/config.toml";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigState {
    Readable,
    Missing,
    Unreadable,
    NotAFile,
}

impl ConfigState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Readable => "readable",
            Self::Missing => "missing",
            Self::Unreadable => "unreadable",
            Self::NotAFile => "not_a_file",
        }
    }
}

#[derive(Debug)]
pub struct ConfigLocation {
    pub path: PathBuf,
    pub explicit: bool,
}

impl ConfigLocation {
    pub fn resolve(override_path: Option<PathBuf>) -> Self {
        Self {
            explicit: override_path.is_some(),
            path: override_path.unwrap_or_else(|| PathBuf::from(DEFAULT_CONFIG_PATH)),
        }
    }

    pub fn inspect(&self) -> ConfigState {
        match fs::metadata(&self.path) {
            Ok(meta) if !meta.is_file() => ConfigState::NotAFile,
            Ok(_) => match File::open(&self.path) {
                Ok(_) => ConfigState::Readable,
                Err(error) if error.kind() == ErrorKind::NotFound => ConfigState::Missing,
                Err(_) => ConfigState::Unreadable,
            },
            Err(error) if error.kind() == ErrorKind::NotFound => {
                if fs::symlink_metadata(&self.path).is_ok() {
                    ConfigState::Unreadable
                } else {
                    ConfigState::Missing
                }
            }
            Err(_) => ConfigState::Unreadable,
        }
    }

    pub fn invalid(&self, state: ConfigState) -> bool {
        match state {
            ConfigState::Missing => self.explicit,
            ConfigState::Unreadable | ConfigState::NotAFile => true,
            ConfigState::Readable => false,
        }
    }
}
