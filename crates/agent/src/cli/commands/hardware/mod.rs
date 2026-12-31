mod cancel;
mod agent;
mod remote;

use crate::{
    backend::{
        lifecycle::SessionLease,
        openrgb::{Client, Result, Session, Target},
    },
    cli::hardware_args::{BenchmarkOptions, TestOptions},
    output::hardware as output,
};
use notify_light_core::{
    config::{Lifecycle, Rendering},
    ring::{Direction, Progress, Rgb, RingState, RingStyle, LED_COUNT},
};
use std::{
    io::{self, IsTerminal, Write},
    net::SocketAddr,
    path::Path,
    process::ExitCode,
    thread,
    time::{Duration, Instant},
};

fn finish(result: Result<()>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(5)
        }
    }
}

fn connect(target: &Target) -> Result<Session> {
    Client::connect(target.endpoint)?.select(target)
}

pub(in crate::cli) fn devices(endpoint: SocketAddr, json: bool, lifecycle: Lifecycle) -> ExitCode {
    finish((|| {
        let _lease = SessionLease::acquire(endpoint, lifecycle, false)?;
        Client::connect(endpoint).map(|client| output::devices(&client, json))
    })())
}

fn with_lifecycle(endpoint: SocketAddr, lifecycle: Lifecycle, run: impl FnOnce() -> Result<()>) -> Result<()> {
    cancel::install()?;
    let lease = SessionLease::acquire(endpoint, lifecycle, true)?;
    let result = if cancel::cancelled() { Err("interrupted before LED updates".into()) } else { run() };
    // A failed SDK operation may leave the last frame visible. Release the
    // lease but leave the process running for explicit recovery in that case.
    result?;
    lease.finish()?;
    if cancel::cancelled() {
        return Err("interrupted".into());
    }
    Ok(())
}

pub(in crate::cli) fn apply(state: RingState, target: Target, style: RingStyle, lifecycle: Lifecycle) -> ExitCode {
    finish(with_lifecycle(target.endpoint, lifecycle, || {
        let mut session = connect(&target)?;
        if cancel::cancelled() {
            return Err("interrupted before LED updates".into());
        }
        session.write(&state.render(style))?;
        output::submitted();
        Ok(())
    }))
}

fn wait(duration: Duration) {
    let deadline = Instant::now() + duration;
    while !cancel::cancelled() {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        thread::sleep(left.min(Duration::from_millis(50)));
    }
}

/// Restore the known prototype idle frame, not the original device mode or profile.
/// A failed/invalidated connection must never be reopened to attempt restoration.
fn with_session(
    target: &Target,
    style: RingStyle,
    run: impl FnOnce(&mut Session) -> Result<()>,
) -> Result<()> {
    let mut session = connect(target)?;
    if cancel::cancelled() {
        return Err("interrupted before LED updates".into());
    }
    let result = run(&mut session);
    let restored = session.write(&RingState::Idle.render(style));
    if restored.is_ok() {
        output::restored();
    } else if let Err(ref e) = restored {
        eprintln!("warning: could not restore idle: {e}; restore explicitly after rediscovery");
    }
    result?;
    restored?;
    Ok(())
}

/// Run the finite software animation using the selected preset FPS and one lease.
/// Sample elapsed time, not frame count, so slow sends never extend the timeline
/// or trigger a burst of catch-up frames.
pub(in crate::cli) fn complete(target: Target, render: Rendering, lifecycle: Lifecycle) -> ExitCode {
    finish(with_lifecycle(target.endpoint, lifecycle, || {
        with_session(&target, render.style, |session| {
            let duration = Duration::from_millis(u64::from(render.completion.duration_ms()));
            println!(
                "Completion · {} breaths · {:.2} s · {} FPS",
                render.completion.repetitions(), duration.as_secs_f64(), render.fps
            );
            agent::completion(session, render)?;
            // with_session submits the exact final idle frame, including on cancellation.
            Ok(())
        })
    }))
}

/// Consume local lifecycle events from stdin. Hardware writes are opt-in via --apply.
pub(in crate::cli) fn agent(target: Option<Target>, render: Rendering, lifecycle: Lifecycle) -> ExitCode {
    let result = match target {
        Some(target) => with_lifecycle(target.endpoint, lifecycle, || {
            with_session(&target, render.style, |session| agent::run(Some(session), render))
        }),
        None => cancel::install().and_then(|_| agent::run(None, render)),
    };
    finish(result)
}

pub(in crate::cli) fn remote_agent(
    server: SocketAddr, token: &Path, target: Option<Target>, render: Rendering, lifecycle: Lifecycle,
) -> ExitCode {
    finish(cancel::install().and_then(|_| remote::run(server, token, target, render, lifecycle)))
}

fn test_frame(led: usize, brightness: u8) -> [Rgb; LED_COUNT] {
    let mut frame = [Rgb(0, 0, 0); LED_COUNT];
    let level = (u16::from(brightness) * 255 / 100) as u8;
    frame[led] = Rgb(level, 0, 0);
    frame
}

fn test_run(session: &mut Session, options: &TestOptions) -> Result<()> {
    let mut index = options
        .led
        .unwrap_or_else(|| options.direction.index_at(0, options.style.offset));
    let mut brightness = options.brightness;
    if options.led.is_some() {
        println!("LED {index} at {brightness}% red for 1 second");
        session.write(&test_frame(index, brightness))?;
        wait(Duration::from_secs(1));
        return Ok(());
    }

    let mut input = cancel::TerminalInput::open()?;
    let step = if options.direction == Direction::Forward {
        1
    } else {
        LED_COUNT - 1
    };
    println!("LED tester — n: next, p: previous, 0–14: select, b PERCENT: brightness, q: quit");
    while !cancel::cancelled() {
        session.write(&test_frame(index, brightness))?;
        print!("LED {index:02} / {brightness}% > ");
        io::stdout().flush().map_err(|e| e.to_string())?;
        let Some(line) = input.read_command()? else {
            break;
        };
        if cancel::cancelled() {
            break;
        }
        let command = line.trim();
        match command {
            "q" => break,
            "n" => index = (index + step) % LED_COUNT,
            "p" => index = (index + LED_COUNT - step) % LED_COUNT,
            _ => {
                if let Some(value) = command.strip_prefix("b ") {
                    match value.parse::<u8>() {
                        Ok(n @ 1..=100) => brightness = n,
                        _ => eprintln!("Enter brightness from 1 to 100."),
                    }
                } else {
                    match command.parse::<usize>() {
                        Ok(n) if n < LED_COUNT => index = n,
                        _ => eprintln!("Enter n, p, q, an LED index 0–14, or b PERCENT."),
                    }
                }
            }
        }
    }
    Ok(())
}

pub(in crate::cli) fn test(options: TestOptions, lifecycle: Lifecycle) -> ExitCode {
    if options.led.is_none() && !io::stdin().is_terminal() {
        eprintln!(
            "error: interactive test needs a terminal; use --led INDEX for a one-second test"
        );
        return ExitCode::from(2);
    }
    finish(with_lifecycle(options.target.endpoint, lifecycle, || {
        with_session(&options.target, options.style, |session| test_run(session, &options))
    }))
}

fn benchmark_run(session: &mut Session, options: &BenchmarkOptions) -> Result<()> {
    let interval = Duration::from_secs_f64(1.0 / f64::from(options.fps));
    let started = Instant::now();
    let mut sent = 0usize;
    let mut total = Duration::ZERO;
    let mut maximum = Duration::ZERO;
    println!(
        "Submitting up to {} frames at {} FPS",
        options.frames, options.fps
    );
    for index in 0..options.frames {
        if cancel::cancelled() {
            break;
        }
        let tick = Instant::now();
        let percent = f64::from(index) * 100.0 / f64::from(options.frames - 1);
        let state = RingState::Progress(
            Progress::from_percent(percent).expect("bounded progress"),
            options.direction,
        );
        let frame = state.render(options.style);
        let send_start = Instant::now();
        session.write(&frame)?;
        let elapsed = send_start.elapsed();
        total += elapsed;
        maximum = maximum.max(elapsed);
        sent += 1;
        // Never catch up with a burst after a slow write.
        wait(interval.saturating_sub(tick.elapsed()));
    }
    output::benchmark(
        sent,
        started.elapsed().as_secs_f64(),
        total.as_secs_f64() * 1000.0 / sent.max(1) as f64,
        maximum.as_secs_f64() * 1000.0,
    );
    Ok(())
}

pub(in crate::cli) fn benchmark(options: BenchmarkOptions, lifecycle: Lifecycle) -> ExitCode {
    finish(with_lifecycle(options.target.endpoint, lifecycle, || {
        with_session(&options.target, options.style, |session| benchmark_run(session, &options))
    }))
}
