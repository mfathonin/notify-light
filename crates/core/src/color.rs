//! Optional per-device output correction, independent of rendering and transport.
use crate::ring::Rgb;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorCorrection {
    #[default]
    None,
    /// Clear the lowest two bits of each output channel.
    Sixbit,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn correction_is_opt_in_and_masks_each_channel() {
        let raw = Rgb(0xB7, 0x97, 0x2D);
        assert_eq!(ColorCorrection::default().apply(raw), raw);
        assert_eq!(ColorCorrection::Sixbit.apply(raw), Rgb(0xB4, 0x94, 0x2C));
        assert_eq!(ColorCorrection::Sixbit.apply(Rgb(0xFF, 0xFD, 0xF0)), Rgb(0xFC, 0xFC, 0xF0));
        assert_eq!(ColorCorrection::Sixbit.apply(Rgb(0, 1, 3)), Rgb(0, 0, 0));
    }
}

impl ColorCorrection {
    pub fn is_default(&self) -> bool {
        *self == Self::None
    }

    pub fn apply(self, color: Rgb) -> Rgb {
        match self {
            Self::None => color,
            Self::Sixbit => Rgb(color.0 & 0xfc, color.1 & 0xfc, color.2 & 0xfc),
        }
    }
}
