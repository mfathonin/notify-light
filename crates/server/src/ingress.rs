use axum::{
    extract::{DefaultBodyLimit, FromRequest, Request, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use notify_light_core::progress::Progress;
use notify_light_server::{
    arbitration::ActiveState,
    storage::{EventUpdate, Receipt, StorageError, UpdateKind},
};
use serde::{Deserialize, Serialize};
use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{task, time::timeout};

use crate::producers::{authenticate, Producer};
use crate::runtime::EventBackend;

#[derive(Clone)]
struct Ingress {
    producers: Arc<[Producer]>,
    backend: EventBackend,
}

pub(super) fn router(backend: EventBackend, producers: Vec<Producer>) -> Router {
    Router::new()
        .route("/v1/events", post(accept_event))
        .layer(DefaultBodyLimit::max(4096))
        .with_state(Ingress {
            producers: producers.into(),
            backend,
        })
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum EventKind {
    Progress,
    Indeterminate,
    Alert,
    Complete,
    Recover,
    Acknowledge,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    request_id: String,
    correlation: String,
    kind: EventKind,
    progress: Option<f64>,
    expires_at: Option<u64>,
}

impl Event {
    fn update_kind(&self, priority: i32) -> Option<UpdateKind> {
        let state = match (&self.kind, self.progress, self.expires_at) {
            (EventKind::Progress, Some(value), _) => {
                ActiveState::Progress(Progress::from_percent(value)?)
            }
            (EventKind::Indeterminate, None, _) => ActiveState::Indeterminate,
            (EventKind::Alert, None, _) => ActiveState::Alert,
            (EventKind::Complete, None, None) => return Some(UpdateKind::Complete),
            (EventKind::Recover, None, None) => return Some(UpdateKind::Recover),
            (EventKind::Acknowledge, None, None) => return Some(UpdateKind::Acknowledge),
            _ => return None,
        };
        Some(UpdateKind::Active {
            state,
            priority,
            expires_at: self.expires_at,
        })
    }
}

#[derive(Serialize)]
struct Accepted {
    revision: u64,
    duplicate: bool,
}

#[derive(Serialize)]
struct Failure {
    error: &'static str,
}

fn failure(status: StatusCode, error: &'static str) -> Response {
    (status, Json(Failure { error })).into_response()
}

async fn accept_event(State(ingress): State<Ingress>, request: Request) -> Response {
    let Some(producer) = authenticate(&ingress.producers, request.headers()) else {
        return (
            [(header::WWW_AUTHENTICATE, "Bearer")],
            failure(StatusCode::UNAUTHORIZED, "authentication_required"),
        )
            .into_response();
    };

    let event = match timeout(
        Duration::from_secs(5),
        Json::<Event>::from_request(request, &ingress),
    )
    .await
    {
        Ok(Ok(Json(event))) => event,
        Ok(Err(error)) => return failure(error.status(), "invalid_event_body"),
        Err(_) => return failure(StatusCode::REQUEST_TIMEOUT, "body_timeout"),
    };
    let Some(kind) = event.update_kind(producer.priority) else {
        return failure(StatusCode::UNPROCESSABLE_ENTITY, "invalid_event");
    };

    // One SQLite writer at a time. Saturated requests retry with the same request ID.
    let Ok(mut store) = ingress.backend.store.clone().try_lock_owned() else {
        return failure(StatusCode::SERVICE_UNAVAILABLE, "storage_busy");
    };
    let source = producer.source.clone();
    let target = producer.target.clone();
    let Ok(accepted_at) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return failure(StatusCode::INTERNAL_SERVER_ERROR, "server_clock_error");
    };
    let committed = ingress.backend.committed.clone();
    let result = task::spawn_blocking(move || {
        let receipt = store.accept(
            EventUpdate {
                source: &source,
                target: &target,
                request_id: &event.request_id,
                correlation: &event.correlation,
                kind,
            },
            accepted_at.as_secs(),
        )?;
        // Publish from the worker so disconnecting after commit cannot hide an update.
        drop(store);
        if !receipt.duplicate {
            committed.send_replace(());
        }
        Ok(receipt)
    })
    .await;

    match result {
        Ok(Ok(Receipt {
            revision,
            duplicate,
        })) => {
            let status = if duplicate {
                StatusCode::OK
            } else {
                StatusCode::CREATED
            };
            (
                status,
                Json(Accepted {
                    revision,
                    duplicate,
                }),
            )
                .into_response()
        }
        Ok(Err(StorageError::InvalidInput(_))) => {
            failure(StatusCode::UNPROCESSABLE_ENTITY, "invalid_event")
        }
        Ok(Err(StorageError::ConflictingRequest)) => {
            failure(StatusCode::CONFLICT, "request_conflict")
        }
        Ok(Err(StorageError::SnapshotLimit)) => failure(StatusCode::CONFLICT, "target_capacity"),
        other => {
            eprintln!("notify-light-server: event storage failed: {other:?}");
            failure(StatusCode::INTERNAL_SERVER_ERROR, "storage_error")
        }
    }
}
