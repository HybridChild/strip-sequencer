//! What a lookup answers: a color, and how long it stays.

use core::num::NonZeroU32;

use crate::color::Color;

/// The color at one place on a timeline, and how long it stays as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Sample {
    /// What shows there.
    pub color: Color,
    /// How long it stays, counted from that place.
    pub hold: Hold,
}

impl Sample {
    /// What shows with no sequence loaded.
    pub(crate) const NOTHING: Self = Self {
        color: Color::BLACK,
        hold: Hold::Forever,
    };
}

/// How long something stays as it is.
///
/// Nothing changes before a hold has passed, but it can still be the same afterwards. A hold
/// ends with its step, even if the next step has the same color.
///
/// The variants are in order of urgency, so the `min()` of several holds is the first change.
// The order comes from `derive(Ord)`, so never move a variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Hold {
    /// It is changing all the time, as in a fade.
    Changing,
    /// It stays for this many milliseconds.
    For(NonZeroU32),
    /// It never changes again.
    Forever,
}

impl Hold {
    /// Creates a hold of `ms` milliseconds, which for 0 is [`Changing`](Self::Changing).
    pub const fn for_ms(ms: u32) -> Self {
        match NonZeroU32::new(ms) {
            Some(ms) => Self::For(ms),
            None => Self::Changing,
        }
    }
}
