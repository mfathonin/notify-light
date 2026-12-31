mod gotify;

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
    storage::{EventStore, EventUpdate, Receipt, StorageError, UpdateKind},
};
use serde::{Deserialize, Serialize};
use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{task, time::timeout};
use crate::runtime::EventBackend;

use crate::producers::{authenticate, Producer};

#[derive(Clone)]
struct Ingress {
    producers: Arc<[Producer]>,
    backend: EventBackend,
}

pub(super) fn router(backend: EventBackend, producers: Vec<Producer>) -> Router {
    Router::new()
        .route("/v1/events", post(accept_event))
        .route("/message", post(gotify::accept_message))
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
    route: Option<String>,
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
    let Some(route) = producer.route(event.route.as_deref()) else {
        return failure(StatusCode::FORBIDDEN, "route_not_allowed");
    };
    let Some(kind) = event.update_kind(route.priority) else {
        return failure(StatusCode::UNPROCESSABLE_ENTITY, "invalid_event");
    };

    let source = producer.source.clone();
    let target = route.target.clone();
    let result = persist(&ingress, move |store, accepted_at| {
        store.accept(
            EventUpdate {
                source: &source,
                target: &target,
                request_id: &event.request_id,
                correlation: &event.correlation,
                kind,
            },
            accepted_at,
        ).map(|receipt| {
            let changed = !receipt.duplicate;
            (receipt, changed)
        })
    })
    .await;

    match result {
        Ok(Receipt {
            revision,
            duplicate,
        }) => {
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
        Err(error) => error,
    }
}

async fn persist<T: std::fmt::Debug + Send + 'static>(
    ingress: &Ingress,
    operation: impl FnOnce(&mut EventStore, u64) -> Result<(T, bool), StorageError> + Send + 'static,
) -> Result<T, Response> {
    // One SQLite writer at a time. Saturated requests get a retryable response.
    let Ok(mut store) = ingress.backend.store.clone().try_lock_owned() else {
        return Err(failure(StatusCode::SERVICE_UNAVAILABLE, "storage_busy"));
    };
    let Ok(accepted_at) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return Err(failure(
            StatusCode::INTERNAL_SERVER_ERROR,
            "server_clock_error",
        ));
    };
    let committed = ingress.backend.committed.clone();
    match task::spawn_blocking(move || {
        let (value, changed) = operation(&mut store, accepted_at.as_secs())?;
        drop(store);
        if changed {
            committed.send_replace(());
        }
        Ok(value)
    }).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(StorageError::InvalidInput(_))) => {
            Err(failure(StatusCode::UNPROCESSABLE_ENTITY, "invalid_event"))
        }
        Ok(Err(StorageError::ConflictingRequest)) => {
            Err(failure(StatusCode::CONFLICT, "request_conflict"))
        }
        Ok(Err(StorageError::SnapshotLimit)) => {
            Err(failure(StatusCode::CONFLICT, "target_capacity"))
        }
        other => {
            eprintln!("notify-light-server: event storage failed: {other:?}");
            Err(failure(StatusCode::INTERNAL_SERVER_ERROR, "storage_error"))
        }
    }
}
