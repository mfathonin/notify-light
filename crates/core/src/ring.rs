//! Hardware-independent rendering for the initial reference ring.

pub use crate::progress::Progress;
use crate::state::DesiredState;

pub const LED_COUNT: usize = 15;
pub const START_OFFSET: usize = 1;
pub const IDLE: Rgb = Rgb(0xB7, 0x97, 0x2D);
pub const ACTIVE: Rgb = Rgb(0x25, 0x63, 0xEB);
pub const COMPLETION: Rgb = Rgb(0x22, 0xC5, 0x5E);
pub const DEFAULT_COMPLETION_MS: u32 = 4500;
pub const MIN_COMPLETION_MS: u32 = 1500;
pub const MAX_COMPLETION_MS: u32 = 7000;
pub const DEFAULT_COMPLETION_REPETITIONS: u32 = 3;
pub const MAX_COMPLETION_REPETITIONS: u32 = 5;
pub const COMPLETION_ENTER_MS: u32 = 250;
pub const COMPLETION_EXIT_MS: u32 = 500;
pub const MIN_BREATH_MS: u32 = 750;
const BASE_BRIGHTNESS: f64 = 0.43;
const BOUNDARY_OPACITY: f64 = 0.60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    fn blend(self, target: Self, alpha: f64) -> Self {
        let channel = |base: u8, next: u8| {
            (f64::from(base) + (f64::from(next) - f64::from(base)) * alpha).round() as u8
        };
        Self(
            channel(self.0, target.0),
            channel(self.1, target.1),
            channel(self.2, target.2),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    #[default]
    Forward,
    Reverse,
}

impl Direction {
    /// Map traversal steps to physical LEDs, mirroring about the LED 0 origin.
    pub fn index_at(self, step: usize, offset: usize) -> usize {
        let forward = (offset + step % LED_COUNT) % LED_COUNT;
        match self {
            Self::Forward => forward,
            Self::Reverse => (LED_COUNT - forward) % LED_COUNT,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Forward => "forward",
            Self::Reverse => "reverse",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum RingState {
    Idle,
    Progress(Progress, Direction),
}

#[derive(Clone, Copy, Debug)]
pub struct RingStyle {
    pub offset: usize,
    pub idle: Rgb,
    pub active: Rgb,
    pub base_brightness: f64,
    pub boundary_opacity: f64,
}

impl Default for RingStyle {
    fn default() -> Self {
        Self {
            offset: START_OFFSET,
            idle: IDLE,
            active: ACTIVE,
            base_brightness: BASE_BRIGHTNESS,
            boundary_opacity: BOUNDARY_OPACITY,
        }
    }
}

impl RingStyle {
    /// Dim the idle color for the base of progress and completion effects.
    pub fn dimmed_idle(self) -> Rgb {
        Rgb(0, 0, 0).blend(self.idle, self.base_brightness)
    }
}

impl RingState {
    pub fn render(self, style: RingStyle) -> [Rgb; LED_COUNT] {
        match self {
            Self::Idle => [style.idle; LED_COUNT],
            Self::Progress(progress, direction) => progress_frame(progress, direction, style),
        }
    }
}

impl DesiredState {
    /// Render the current server state as a single reference-ring frame.
    pub fn render(self, direction: Direction, style: RingStyle) -> Option<[Rgb; LED_COUNT]> {
        Some(match self {
            Self::Idle => RingState::Idle.render(style),
            Self::Progress { percent } => {
                RingState::Progress(Progress::from_percent(percent)?, direction).render(style)
            }
            Self::Indeterminate => std::array::from_fn(|index| {
                if index % 2 == 0 {
                    style.active
                } else {
                    style.dimmed_idle()
                }
            }),
            Self::Alert => {
                let scale = |value: u8| (f64::from(value) * style.base_brightness).round() as u8;
                [Rgb(scale(0xff), scale(0xa0), 0); LED_COUNT]
            }
        })
    }
}

fn progress_frame(progress: Progress, direction: Direction, style: RingStyle) -> [Rgb; LED_COUNT] {
    let base = style.dimmed_idle();
    let filled = progress.percent() / 100.0 * LED_COUNT as f64;
    let mut frame = [base; LED_COUNT];
    // Keep the starting edge soft until the final LED closes the ring.
    let closure = (filled - (LED_COUNT - 1) as f64).clamp(0.0, 1.0);
    let start_opacity = style.boundary_opacity + closure * (1.0 - style.boundary_opacity);

    for step in 0..LED_COUNT {
        let coverage = (filled - step as f64).clamp(0.0, 1.0);
        // Interpret the reference 60% blend as the midpoint of a continuous
        // curve: no sudden jump in opacity when a fractional LED becomes full.
        let opacity = if coverage <= 0.5 {
            coverage * 2.0 * style.boundary_opacity
        } else {
            style.boundary_opacity + (coverage - 0.5) * 2.0 * (1.0 - style.boundary_opacity)
        };
        let opacity = if step == 0 {
            opacity.min(start_opacity)
        } else {
            opacity
        };
        let index = direction.index_at(step, style.offset);
        frame[index] = base.blend(style.active, opacity);
    }

    frame
}


/// A bounded, hardware-independent completion timeline. The caller owns pacing.
#[derive(Clone, Copy, Debug)]
pub struct CompletionStyle {
    color: Rgb,
    duration_ms: u32,
    repetitions: u32,
}

impl Default for CompletionStyle {
    fn default() -> Self {
        Self {
            color: COMPLETION,
            duration_ms: DEFAULT_COMPLETION_MS,
            repetitions: DEFAULT_COMPLETION_REPETITIONS,
        }
    }
}

impl CompletionStyle {
    pub fn new(color: Rgb, duration_ms: u32, repetitions: u32) -> Option<Self> {
        if !(MIN_COMPLETION_MS..=MAX_COMPLETION_MS).contains(&duration_ms)
            || !(1..=MAX_COMPLETION_REPETITIONS).contains(&repetitions)
            || duration_ms < COMPLETION_ENTER_MS + COMPLETION_EXIT_MS + repetitions * MIN_BREATH_MS
        {
            return None;
        }
        Some(Self { color, duration_ms, repetitions })
    }

    pub fn duration_ms(self) -> u32 { self.duration_ms }
    pub fn repetitions(self) -> u32 { self.repetitions }
    pub fn color(self) -> Rgb { self.color }

    /// Crossfade from full progress through dimmed idle and success, then restore exact idle.
    /// Elapsed times after the deadline always render idle.
    pub fn frame(self, elapsed: std::time::Duration, style: RingStyle) -> [Rgb; LED_COUNT] {
        let ms = elapsed.as_secs_f64() * 1000.0;
        let enter = f64::from(COMPLETION_ENTER_MS);
        let end = f64::from(self.duration_ms);
        let fade = end - f64::from(COMPLETION_EXIT_MS);
        // Use the same dimmed amber (or configured idle color) as progress,
        // so decreasing success intensity restores the background rather than
        // fading the success color toward black.
        let trough = style.dimmed_idle();
        let smooth = |t: f64| (1.0 - (std::f64::consts::PI * t).cos()) / 2.0;
        let color = if ms >= end {
            style.idle
        } else if ms < enter {
            style.active.blend(trough, smooth(ms / enter))
        } else if ms < fade {
            let phase = (ms - enter) / (fade - enter) * f64::from(self.repetitions);
            let intensity = (1.0 - (std::f64::consts::TAU * phase).cos()) / 2.0;
            trough.blend(self.color, intensity)
        } else {
            trough.blend(style.idle, smooth((ms - fade) / (end - fade)))
        };
        [color; LED_COUNT]
    }
}
