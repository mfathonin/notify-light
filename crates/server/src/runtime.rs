use axum::{http::header, routing::get, Router};
use notify_light_server::storage::EventStore;
use std::{error::Error, future::IntoFuture, time::Duration};
use tokio::{
    net::TcpListener,
    signal::unix::{signal, SignalKind},
    sync::oneshot,
};

use crate::{config::Config, ingress, producers};

pub(super) async fn run(config: Config) -> Result<(), Box<dyn Error>> {
    let producers = producers::load(config.producers)?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let listener = TcpListener::bind(config.listen)
        .await
        .map_err(|error| format!("cannot bind {}: {error}", config.listen))?;
    // Complete initialization before accepting HTTP requests.
    let store = EventStore::open(&config.database)
        .map_err(|error| format!("cannot open database {:?}: {error}", config.database))?;
    let app = Router::new()
        .route(
            "/healthz",
            get(|| async {
                (
                    [
                        (header::CONTENT_TYPE, "application/json"),
                        (header::CACHE_CONTROL, "no-store"),
                    ],
                    r#"{"status":"ok"}"#,
                )
            }),
        )
        .merge(ingress::router(store, producers));
    eprintln!(
        "notify-light-server listening on {}",
        listener.local_addr()?
    );

    let (shutdown, stop) = oneshot::channel();
    let server = axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = stop.await;
        })
        .into_future();
    tokio::pin!(server);
    tokio::select! {
        result = &mut server => result?,
        _ = wait_for_signal(&mut interrupt, &mut terminate) => {
            let _ = shutdown.send(());
            match tokio::time::timeout(Duration::from_secs(5), &mut server).await {
                Ok(result) => result?,
                Err(_) => eprintln!("notify-light-server: shutdown grace period elapsed"),
            }
        }
    }
    Ok(())
}

async fn wait_for_signal(
    interrupt: &mut tokio::signal::unix::Signal,
    terminate: &mut tokio::signal::unix::Signal,
) {
    tokio::select! {
        _ = interrupt.recv() => {}
        _ = terminate.recv() => {}
    }
}
