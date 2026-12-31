use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use notify_light_core::state::{read_token, DesiredState, TOKEN_LENGTH};
use notify_light_server::arbitration::{effective_notification, ActiveState};
use serde::Deserialize;
use std::{
    error::Error,
    path::PathBuf,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use subtle::ConstantTimeEq;
use tokio::{
    sync::Semaphore,
    task,
    time::{sleep_until, timeout, Instant},
};

use crate::{
    producers::{bearer_token, Producer},
    runtime::EventBackend,
};

const MAX_WAIT: Duration = Duration::from_secs(25);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DeviceConfig {
    target: String,
    token_file: PathBuf,
}

pub(super) struct Device {
    target: String,
    token: [u8; TOKEN_LENGTH],
    waiter: Semaphore,
}

pub(super) fn enroll(
    configs: Vec<DeviceConfig>,
    producers: &[Producer],
) -> Result<Vec<Device>, Box<dyn Error>> {
    if configs.len() > 64 {
        return Err("configure at most 64 enrolled devices".into());
    }
    let mut devices: Vec<Device> = Vec::with_capacity(configs.len());
    for config in configs {
        let target = config.target;
        if target.trim().is_empty() || target.len() > 128 || target.chars().any(char::is_control) {
            return Err("device target must be a valid event identifier".into());
        }
        let token = read_token(&config.token_file)
            .map_err(|error| format!("device token file {:?}: {error}", config.token_file))?;
        if devices.iter().any(|device| device.target == target) {
            return Err("enrolled device targets must be unique".into());
        }
        if devices
            .iter()
            .any(|device| bool::from(device.token.ct_eq(&token)))
            || producers.iter().any(|producer| producer.matches(&token))
        {
            return Err("device tokens must be unique across producers and devices".into());
        }
        devices.push(Device {
            target,
            token,
            waiter: Semaphore::new(1),
        });
    }
    Ok(devices)
}

#[derive(Clone)]
struct Delivery {
    backend: EventBackend,
    devices: Arc<[Device]>,
}

pub(super) fn router(backend: EventBackend, devices: Vec<Device>) -> Router {
    Router::new()
        .route("/v1/state", get(state))
        .with_state(Delivery {
            backend,
            devices: devices.into(),
        })
}

struct Snapshot {
    desired: DesiredState,
    expires_at: Option<u64>,
}

async fn read_snapshot(backend: &EventBackend, device: &Device) -> Result<Snapshot, StatusCode> {
    let guard = timeout(Duration::from_secs(1), backend.store.clone().lock_owned())
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let target = device.target.clone();
    task::spawn_blocking(move || {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .as_secs();
        let records = guard.active_snapshot(&target, now).map_err(|error| {
            eprintln!("notify-light-server: could not read active state: {error}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
        Ok(match effective_notification(&records, &target, now) {
            None => Snapshot {
                desired: DesiredState::Idle,
                expires_at: None,
            },
            Some(current) => Snapshot {
                expires_at: current.expires_at,
                desired: match current.state {
                    ActiveState::Progress(value) => DesiredState::Progress {
                        percent: value.percent(),
                    },
                    ActiveState::Indeterminate => DesiredState::Indeterminate,
                    ActiveState::Alert => DesiredState::Alert,
                },
            },
        })
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
}

async fn state(State(delivery): State<Delivery>, headers: HeaderMap) -> Response {
    let mut matched = None;
    if let Some(token) = bearer_token(&headers) {
        for device in delivery.devices.iter() {
            if bool::from(device.token.ct_eq(token)) {
                matched = Some(device);
            }
        }
    }
    let Some(device) = matched else {
        return (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Bearer")],
        )
            .into_response();
    };
    let Ok(_waiter) = device.waiter.try_acquire() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let previous = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|etag| etag.to_str().ok());
    // Subscribe before the initial read to avoid losing a concurrent commit.
    let mut notices = delivery.backend.committed.subscribe();
    let deadline = Instant::now() + MAX_WAIT;
    loop {
        let snapshot = match read_snapshot(&delivery.backend, device).await {
            Ok(snapshot) => snapshot,
            Err(status) => return status.into_response(),
        };
        let tag = match snapshot.desired {
            DesiredState::Idle => "\"idle\"".to_owned(),
            DesiredState::Indeterminate => "\"indeterminate\"".to_owned(),
            DesiredState::Alert => "\"alert\"".to_owned(),
            DesiredState::Progress { percent } => {
                format!("\"progress-{:016x}\"", percent.to_bits())
            }
        };
        let response_headers = [
            (header::ETAG, tag.as_str()),
            (header::CACHE_CONTROL, "private, no-store"),
        ];
        if previous != Some(tag.as_str()) {
            return (response_headers, Json(snapshot.desired)).into_response();
        }
        let now = Instant::now();
        if now >= deadline {
            return (StatusCode::NOT_MODIFIED, response_headers).into_response();
        }
        let wait = deadline.duration_since(now);
        let wait = snapshot
            .expires_at
            .and_then(|expires| {
                let time = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
                Some(wait.min(Duration::from_secs(expires).saturating_sub(time)))
            })
            .unwrap_or(wait);
        tokio::select! {
            _ = sleep_until(now + wait) => {}
            _ = notices.changed() => {}
        }
    }
}
