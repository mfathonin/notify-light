//! Validated determinate progress shared by rendering and event processing.

/// Zero is active progress, not idle; 100 does not imply completion.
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
