//! The curves a fade can follow.

use crate::fixed::div_65535;

/// The curve that a fade follows from one color to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transition {
    /// Moves evenly.
    Linear,
    /// Starts slowly and gets faster.
    EaseIn,
    /// Starts fast and gets slower.
    EaseOut,
    /// Is slow at both ends.
    EaseInOut,
}

impl Transition {
    /// Returns how far along the curve is at `t`, where both run from 0 to 65535.
    ///
    /// This is what a fade does to its progress before it blends the colors, for a function
    /// that eases something of its own. It is exact at both ends, and never steps backwards as
    /// `t` grows.
    pub const fn ease(self, t: u16) -> u16 {
        // Every product is at most 65535², which `div_65535()` can take. Halfway, the two parts
        // of `EaseInOut` meet at 32766 and 32769.
        let done = t as u32;
        let left = 65535 - done;
        let eased = match self {
            Self::Linear => done,
            Self::EaseIn => div_65535(done * done),
            Self::EaseOut => 65535 - div_65535(left * left),
            Self::EaseInOut if t < 32768 => div_65535(2 * done * done),
            Self::EaseInOut => 65535 - div_65535(2 * left * left),
        };
        eased as u16
    }
}
