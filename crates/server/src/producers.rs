use axum::http::{header, HeaderMap};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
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
    #[serde(default)]
    routes: BTreeMap<String, Route>,
    gotify: Option<GotifyConfig>,
    token_file: PathBuf,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Route {
    pub(super) target: String,
    pub(super) priority: i32,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GotifyConfig {
    pub(super) app_id: u32,
    #[serde(default = "default_gotify_ttl")]
    pub(super) ttl_seconds: u64,
}

fn default_gotify_ttl() -> u64 {
    30
}

pub(super) struct Producer {
    pub(super) source: String,
    default_route: Route,
    routes: BTreeMap<String, Route>,
    gotify: Option<GotifyConfig>,
    token: [u8; TOKEN_LENGTH],
}

impl Producer {
    pub(super) fn route(&self, name: Option<&str>) -> Option<&Route> {
        match name {
            Some(name) => self.routes.get(name),
            None => Some(&self.default_route),
        }
    }

    pub(super) fn default_route(&self) -> &Route {
        &self.default_route
    }
}

pub(super) fn load(configs: Vec<ProducerConfig>) -> Result<Vec<Producer>, Box<dyn Error>> {
    if configs.len() > 64 {
        return Err("configure at most 64 producers".into());
    }
    let mut producers: Vec<Producer> = Vec::with_capacity(configs.len());
    for config in configs {
        if !valid_identifier(&config.source) || !valid_identifier(&config.target) {
            return Err("producer source and target must be valid event identifiers".into());
        }
        if config.routes.len() > 16
            || config
                .routes
                .iter()
                .any(|(name, route)| !valid_identifier(name) || !valid_identifier(&route.target))
        {
            return Err(
                "configure at most 16 named routes per producer, with valid names and targets"
                    .into(),
            );
        }
        if let Some(gotify) = config.gotify {
            if gotify.app_id == 0 || !(1..=3600).contains(&gotify.ttl_seconds) {
                return Err(
                    "Gotify app_id must be positive and ttl_seconds between 1 and 3600".into(),
                );
            }
            if !config.routes.is_empty() {
                return Err("a Gotify producer uses its default route".into());
            }
            if producers.iter().any(|producer| {
                producer
                    .gotify
                    .is_some_and(|configured| configured.app_id == gotify.app_id)
            }) {
                return Err("Gotify app_id must be unique".into());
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
            default_route: Route {
                target: config.target,
                priority: config.priority,
            },
            routes: config.routes,
            gotify: config.gotify,
            token,
        });
    }
    Ok(producers)
}

fn valid_identifier(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 128 && !value.chars().any(char::is_control)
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
    match_producer(producers, bearer(headers)?).filter(|producer| producer.gotify.is_none())
}

pub(super) fn authenticate_gotify<'a>(
    producers: &'a [Producer],
    headers: &HeaderMap,
) -> Option<(&'a Producer, GotifyConfig)> {
    let mut keys = headers.get_all("x-gotify-key").iter();
    let token = if let Some(key) = keys.next() {
        if keys.next().is_some() || headers.contains_key(header::AUTHORIZATION) {
            return None;
        }
        key.as_bytes()
    } else {
        bearer(headers)?
    };
    let producer = match_producer(producers, token)?;
    Some((producer, producer.gotify?))
}

fn bearer(headers: &HeaderMap) -> Option<&[u8]> {
    let mut values = headers.get_all(header::AUTHORIZATION).iter();
    let value = values.next()?.to_str().ok()?;
    if values.next().is_some() {
        return None;
    }
    let (scheme, token) = value.split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then_some(token.as_bytes())
}

fn match_producer<'a>(producers: &'a [Producer], token: &[u8]) -> Option<&'a Producer> {
    let token: &[u8; TOKEN_LENGTH] = token.try_into().ok()?;
    let mut matched = None;
    // Compare every token, independent of where the matching producer appears.
    for producer in producers {
        if bool::from(producer.token.ct_eq(token)) {
            matched = Some(producer);
        }
    }
    matched
}
