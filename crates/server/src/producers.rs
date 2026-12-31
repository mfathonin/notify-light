use axum::http::{header, HeaderMap};
use serde::Deserialize;
use std::{
    error::Error,
    fs::{self, File},
    io::Read,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};
use subtle::ConstantTimeEq;

const TOKEN_LENGTH: usize = 64;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ProducerConfig {
    source: String,
    target: String,
    priority: i32,
    token_file: PathBuf,
}

pub(super) struct Producer {
    pub(super) source: String,
    pub(super) target: String,
    pub(super) priority: i32,
    token: [u8; TOKEN_LENGTH],
}

pub(super) fn load(configs: Vec<ProducerConfig>) -> Result<Vec<Producer>, Box<dyn Error>> {
    if configs.len() > 64 {
        return Err("configure at most 64 producers".into());
    }
    let mut producers: Vec<Producer> = Vec::with_capacity(configs.len());
    for config in configs {
        for id in [&config.source, &config.target] {
            if id.trim().is_empty() || id.len() > 128 || id.chars().any(char::is_control) {
                return Err("producer source and target must be valid event identifiers".into());
            }
        }
        let token = read_token(&config.token_file)
            .map_err(|error| format!("producer token file {:?}: {error}", config.token_file))?;
        if producers
            .iter()
            .any(|producer| producer.source == config.source)
        {
            return Err("producer source must be unique".into());
        }
        if producers
            .iter()
            .any(|producer| bool::from(producer.token.ct_eq(&token)))
        {
            return Err("producer tokens must be unique".into());
        }
        producers.push(Producer {
            source: config.source,
            target: config.target,
            priority: config.priority,
            token,
        });
    }
    Ok(producers)
}

fn read_token(path: &Path) -> Result<[u8; TOKEN_LENGTH], Box<dyn Error>> {
    if !path.is_absolute() {
        return Err("token path must be absolute".into());
    }
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.permissions().mode() & 0o077 != 0 {
        return Err("token must be a private regular file (mode 0600 or 0400)".into());
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take((TOKEN_LENGTH + 2) as u64)
        .read_to_end(&mut bytes)?;
    let token = bytes.strip_suffix(b"\n").unwrap_or(&bytes);
    if !token
        .iter()
        .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return Err("token must be 64 lowercase hexadecimal characters".into());
    }
    token
        .try_into()
        .map_err(|_| "token must be 64 lowercase hexadecimal characters".into())
}

pub(super) fn authenticate<'a>(
    producers: &'a [Producer],
    headers: &HeaderMap,
) -> Option<&'a Producer> {
    let mut values = headers.get_all(header::AUTHORIZATION).iter();
    let value = values.next()?.to_str().ok()?;
    if values.next().is_some() {
        return None;
    }
    let (scheme, token) = value.split_once(' ')?;
    let token: &[u8; TOKEN_LENGTH] = token.as_bytes().try_into().ok()?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let mut matched = None;
    // Compare every token, independent of where the matching producer appears.
    for producer in producers {
        if bool::from(producer.token.ct_eq(token)) {
            matched = Some(producer);
        }
    }
    matched
}
