//! Foreground event runtime for the hardware command family.

use super::cancel;
use crate::backend::openrgb::{Result, Session};
use notify_light_core::{
    agent::Event,
    config::Rendering,
    ring::RingState,
};
use std::time::{Duration, Instant};

fn wait(duration: Duration) {
    let deadline = Instant::now() + duration;
    while !cancel::cancelled() {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        std::thread::sleep(left.min(Duration::from_millis(50)));
    }
}

/// Run the bounded completion timeline and submit the exact idle frame at the end.
pub(super) fn completion(session: &mut Session, render: Rendering) -> Result<()> {
    let duration = Duration::from_millis(u64::from(render.completion.duration_ms()));
    let interval = Duration::from_secs_f64(1.0 / f64::from(render.fps));
    let started = Instant::now();
    while !cancel::cancelled() {
        let tick = Instant::now();
        let elapsed = tick.duration_since(started);
        if elapsed >= duration {
            break;
        }
        session.write(&render.completion.frame(elapsed, render.style))?;
        wait(interval.saturating_sub(tick.elapsed()).min(duration.saturating_sub(started.elapsed())));
    }
    if !cancel::cancelled() {
        session.write(&RingState::Idle.render(render.style))?;
    }
    Ok(())
}

fn event_line(input: &mut cancel::TerminalInput) -> Result<Option<String>> {
    input.read_command()
}

pub(super) fn run(mut session: Option<&mut Session>, render: Rendering) -> Result<()> {
    println!("notify-light agent\nInput: idle | progress PERCENT | complete | quit");
    let mut input = cancel::TerminalInput::open()?;
    while !cancel::cancelled() {
        let Some(line) = (match event_line(&mut input) {
            Ok(line) => line,
            Err(error) if error == "terminal command exceeds 256 bytes" => {
                eprintln!("error: {error}");
                continue;
            }
            Err(error) => return Err(error),
        }) else { break };
        if line.trim().is_empty() {
            continue;
        }
        let event = match Event::parse(&line) {
            Ok(event) => event,
            Err(error) => {
                eprintln!("error: {error}");
                continue;
            }
        };
        match event {
            Event::Idle => {
                if let Some(session) = session.as_deref_mut() {
                    session.write(&RingState::Idle.render(render.style))?;
                }
                println!("Agent · idle");
            }
            Event::Progress(progress) => {
                let state = RingState::Progress(progress, render.direction);
                if let Some(session) = session.as_deref_mut() {
                    session.write(&state.render(render.style))?;
                }
                println!("Agent · progress {:.2}%", progress.percent());
            }
            Event::Complete => {
                if let Some(session) = session.as_deref_mut() {
                    completion(session, render)?;
                }
                println!("Agent · complete");
            }
            Event::Quit => break,
        }
    }
    Ok(())
}

