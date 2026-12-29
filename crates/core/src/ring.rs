//! Hardware-independent rendering for the initial reference ring.

pub const LED_COUNT: usize = 15;
pub const START_OFFSET: usize = 1;
pub const IDLE: Rgb = Rgb(0xB7, 0x97, 0x2D);
pub const ACTIVE: Rgb = Rgb(0x25, 0x63, 0xEB);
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

/// A validated, determinate progress value; zero is active, not idle.
#[derive(Clone, Copy, Debug)]
pub struct Progress(f64);

impl Progress {
    pub fn from_percent(value: f64) -> Option<Self> {
        if (0.0..=100.0).contains(&value) {
            Some(Self(if value == 0.0 { 0.0 } else { value }))
        } else {
            None
        }
    }

    pub fn percent(self) -> f64 {
        self.0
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

impl RingState {
    pub fn render(self, style: RingStyle) -> [Rgb; LED_COUNT] {
        match self {
            Self::Idle => [style.idle; LED_COUNT],
            Self::Progress(progress, direction) => progress_frame(progress, direction, style),
        }
    }
}

fn progress_frame(progress: Progress, direction: Direction, style: RingStyle) -> [Rgb; LED_COUNT] {
    let base = Rgb(0, 0, 0).blend(style.idle, style.base_brightness);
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
