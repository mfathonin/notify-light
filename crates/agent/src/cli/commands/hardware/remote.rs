use super::{cancel, connect};
use crate::backend::{
    lifecycle::SessionLease,
    openrgb::{Result, Target},
};
use notify_light_core::{
    config::{Lifecycle, Rendering},
    ring::{Progress, Rgb, RingState, LED_COUNT},
    state::{read_token, DesiredState},
};
use std::{net::SocketAddr, path::Path, time::Duration};

struct Client {
    http: ureq::Agent,
    url: String,
    authorization: String,
    tag: Option<String>,
}

impl Client {
    fn next(&mut self) -> Result<Option<DesiredState>> {
        let mut request = self
            .http
            .get(&self.url)
            .header("Authorization", &self.authorization);
        if let Some(tag) = &self.tag {
            request = request.header("If-None-Match", tag);
        }
        let mut response = request.call().map_err(|_| "state connection failed")?;
        match response.status().as_u16() {
            304 if self.tag.is_some() => return Ok(None),
            200 => {}
            status => return Err(format!("state request returned HTTP {status}")),
        }
        let tag = response
            .headers()
            .get("ETag")
            .and_then(|value| value.to_str().ok())
            .filter(|value| value.len() <= 64)
            .ok_or("state response has no valid ETag")?
            .to_owned();
        let body = response
            .body_mut()
            .with_config()
            .limit(1024)
            .read_to_vec()
            .map_err(|_| "could not read state response")?;
        let state = serde_json::from_slice(&body).map_err(|_| "invalid state response")?;
        self.tag = Some(tag);
        Ok(Some(state))
    }
}

fn frame(state: DesiredState, render: Rendering) -> Result<(&'static str, [Rgb; LED_COUNT])> {
    let style = render.style;
    match state {
        DesiredState::Idle => Ok(("idle", RingState::Idle.render(style))),
        DesiredState::Progress { percent } => {
            let progress = Progress::from_percent(percent).ok_or("invalid progress percentage")?;
            Ok((
                "progress",
                RingState::Progress(progress, render.direction).render(style),
            ))
        }
        DesiredState::Indeterminate => Ok((
            "indeterminate",
            std::array::from_fn(|index| {
                if index % 2 == 0 {
                    style.active
                } else {
                    style.dimmed_idle()
                }
            }),
        )),
        DesiredState::Alert => {
            let scale = |value: u8| (f64::from(value) * style.base_brightness).round() as u8;
            let amber = Rgb(scale(0xff), scale(0xa0), 0);
            Ok(("alert", [amber; LED_COUNT]))
        }
    }
}

fn write(target: &Target, lifecycle: Lifecycle, frame: &[Rgb; LED_COUNT]) -> Result<()> {
    let lease = SessionLease::acquire(target.endpoint, lifecycle, true)?;
    connect(target)?.write(frame)?;
    lease.finish()
}

pub(super) fn run(
    server: SocketAddr,
    token: &Path,
    target: Option<Target>,
    render: Rendering,
    lifecycle: Lifecycle,
) -> Result<()> {
    let token =
        read_token(token).map_err(|error| format!("device token file {token:?}: {error}"))?;
    let config = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(3)))
        .timeout_global(Some(Duration::from_secs(30)))
        .build();
    let mut client = Client {
        http: config.into(),
        url: format!("http://{server}/v1/state"),
        authorization: format!(
            "Bearer {}",
            std::str::from_utf8(&token).expect("ASCII token")
        ),
        tag: None,
    };
    println!("notify-light agent following {server}");
    let mut previous_frame = None;
    let mut previous_state = None;
    let mut backoff = Duration::from_secs(1);
    while !cancel::cancelled() {
        let response = client.next();
        if cancel::cancelled() {
            break;
        }
        match response {
            Ok(Some(state)) => {
                let (label, next_frame) = frame(state, render)?;
                if previous_frame != Some(next_frame) {
                    if let Some(target) = &target {
                        write(target, lifecycle, &next_frame)?;
                    }
                    previous_frame = Some(next_frame);
                }
                if previous_state != Some(state) {
                    match state {
                        DesiredState::Progress { percent } => {
                            println!("Agent · progress {percent:.2}%")
                        }
                        _ => println!("Agent · {label}"),
                    }
                    previous_state = Some(state);
                }
                backoff = Duration::from_secs(1);
            }
            Ok(None) => backoff = Duration::from_secs(1),
            Err(error) => {
                eprintln!("warning: {error}; retrying in {}s", backoff.as_secs());
                client.tag = None;
                cancel::wait(backoff);
                backoff = (backoff * 2).min(Duration::from_secs(30));
            }
        }
    }
    // Match local agent cleanup after an orderly interruption. SDK errors leave
    // the backend available for explicit recovery rather than opening it again.
    let idle = RingState::Idle.render(render.style);
    if previous_frame.is_some_and(|frame| frame != idle) {
        if let Some(target) = &target {
            write(target, lifecycle, &idle)?;
        }
    }
    Ok(())
}
