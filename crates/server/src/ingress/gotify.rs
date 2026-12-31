//! Application message submission compatible with Gotify's POST /message.

use axum::{
    extract::{FromRequest, Multipart, Request, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Form, Json,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::time::timeout;

use super::{failure, persist, Ingress};
use crate::producers::authenticate_gotify;

#[derive(Deserialize)]
struct Message {
    message: String,
    #[serde(default)]
    title: String,
    priority: Option<i32>,
}

#[derive(Serialize)]
struct CreatedMessage {
    id: u64,
    appid: u32,
    message: String,
    title: String,
    priority: i32,
    date: String,
}

pub(super) async fn accept_message(State(ingress): State<Ingress>, request: Request) -> Response {
    let Some((producer, gotify)) = authenticate_gotify(&ingress.producers, request.headers())
    else {
        return failure(StatusCode::UNAUTHORIZED, "authentication_required");
    };
    let message = match timeout(Duration::from_secs(5), read_message(request, &ingress)).await {
        Ok(Ok(message)) if !message.message.trim().is_empty() => message,
        Ok(Ok(_)) => return failure(StatusCode::BAD_REQUEST, "missing_message"),
        Ok(Err(status)) => return failure(status, "invalid_message_body"),
        Err(_) => return failure(StatusCode::REQUEST_TIMEOUT, "body_timeout"),
    };

    let source = producer.source.clone();
    let route = producer.default_route().clone();
    let result = persist(&ingress, move |store, now| {
        store.accept_transient_alert(
            &source,
            &route.target,
            route.priority,
            now,
            gotify.ttl_seconds,
        ).map(|receipt| (receipt, true))
    })
    .await;
    match result {
        Ok((id, date)) => Json(CreatedMessage {
            id,
            appid: gotify.app_id,
            message: message.message,
            title: message.title,
            priority: message.priority.unwrap_or(0),
            date,
        })
        .into_response(),
        Err(error) => error,
    }
}

async fn read_message(request: Request, state: &Ingress) -> Result<Message, StatusCode> {
    let media_type = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .map(|value| value.trim().to_ascii_lowercase());
    match media_type.as_deref() {
        Some("application/json") => Json::<Message>::from_request(request, state)
            .await
            .map(|Json(message)| message)
            .map_err(|error| error.status()),
        Some("application/x-www-form-urlencoded") => Form::<Message>::from_request(request, state)
            .await
            .map(|Form(message)| message)
            .map_err(|error| error.status()),
        Some("multipart/form-data") => {
            let multipart = Multipart::from_request(request, state)
                .await
                .map_err(|error| error.into_response().status())?;
            read_multipart(multipart).await
        }
        _ => Err(StatusCode::UNSUPPORTED_MEDIA_TYPE),
    }
}

async fn read_multipart(mut multipart: Multipart) -> Result<Message, StatusCode> {
    let (mut message, mut title, mut priority) = (None, None, None);
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|error| error.status())?
    {
        let slot = match field.name() {
            Some("message") => &mut message,
            Some("title") => &mut title,
            Some("priority") => &mut priority,
            _ => continue,
        };
        if slot.is_some() || field.file_name().is_some() {
            return Err(StatusCode::BAD_REQUEST);
        }
        *slot = Some(field.text().await.map_err(|error| error.status())?);
    }
    Ok(Message {
        message: message.ok_or(StatusCode::BAD_REQUEST)?,
        title: title.unwrap_or_default(),
        priority: priority
            .map(|value| value.parse().map_err(|_| StatusCode::BAD_REQUEST))
            .transpose()?,
    })
}
