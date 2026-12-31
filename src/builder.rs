//! The builder of a sequence, and the rules it checks.

use core::fmt;
use core::num::NonZeroU32;

use crate::color::Color;
use crate::sequence::{Ends, Sequence, SequenceBuf, Step};
use crate::transition::Transition;

/// The longest that all passes of a finite sequence, or one loop of an endless one, may last.
///
/// It leaves room in an `i32` for a playhead past the end of the sequence, and for the lag of a
/// pixel on top of that.
pub(crate) const MAX_DURATION_MS: u32 = 1 << 29;

/// Fills the room that a sequence does not use, and is never read.
const UNUSED_STEP: Step = Step {
    color: Color::BLACK,
    duration_ms: 0,
    transition: None,
};

/// Builds a sequence of up to `N` steps.
///
/// Every method is a `const fn`, so a sequence that is known when compiling can be a `static` and
/// sit in flash. `N` comes from the type of the sequence:
///
/// ```
/// use strip_sequencer::{Color, SequenceBuf, SequenceBuilder, Transition};
///
/// static COMET: SequenceBuf<2> = SequenceBuilder::new()
///     .hold(Color::RGB_WHITE, 50)
///     .fade_to(Color::BLACK, 450, Transition::Linear)
///     .build_const();
/// ```
///
/// Without a call to [`repeat()`](Self::repeat) the sequence is endless. The rules of a sequence
/// are the variants of [`SequenceError`]. They are checked at the end and not by the methods, so
/// the methods can be called in any order.
#[derive(Debug)]
pub struct SequenceBuilder<const N: usize> {
    steps: [Step; N],
    /// How many steps were given. Only the first `N` of them are kept.
    len: usize,
    repeats: Option<u16>,
    start_color: Option<Color>,
    landing_color: Option<Color>,
}

impl<const N: usize> SequenceBuilder<N> {
    /// Creates a builder of an endless sequence with no steps yet.
    #[expect(
        clippy::new_without_default,
        reason = "`Default::default()` is not const, so it could not build a `static`"
    )]
    pub const fn new() -> Self {
        Self {
            steps: [UNUSED_STEP; N],
            len: 0,
            repeats: None,
            start_color: None,
            landing_color: None,
        }
    }

    /// Adds a step that moves to `color` in `duration_ms`, from wherever the step before it
    /// ended.
    ///
    /// The first step of an endless sequence fades from the color of the last. In a finite one
    /// it fades from the [start color](Self::start_color) in the first pass.
    pub const fn fade_to(self, color: Color, duration_ms: u32, transition: Transition) -> Self {
        self.step(Step {
            color,
            duration_ms,
            transition: Some(transition),
        })
    }

    /// Adds a step that jumps to `color` and stays there for `duration_ms`.
    ///
    /// For 0 ms it is never shown, but the next step fades from its color.
    pub const fn hold(self, color: Color, duration_ms: u32) -> Self {
        self.step(Step {
            color,
            duration_ms,
            transition: None,
        })
    }

    const fn step(mut self, step: Step) -> Self {
        if self.len < N {
            self.steps[self.len] = step;
        }
        self.len += 1;
        self
    }

    /// Sets what a finite sequence shows before it starts, and what its first pass fades from.
    ///
    /// Without it that is black.
    pub const fn start_color(mut self, color: Color) -> Self {
        self.start_color = Some(color);
        self
    }

    /// Sets what a finite sequence shows after it has ended.
    ///
    /// Without it that is the color of the last step.
    pub const fn landing_color(mut self, color: Color) -> Self {
        self.landing_color = Some(color);
        self
    }

    /// Makes the sequence finite, playing its steps `times` times.
    pub const fn repeat(mut self, times: u16) -> Self {
        self.repeats = Some(times);
        self
    }

    /// Builds the sequence, or returns the first rule that it breaks.
    ///
    /// This is for a sequence made from values that are only known at run time. For one in a
    /// `static`, [`build_const()`](Self::build_const) makes a broken rule a compile error.
    pub const fn build(self) -> Result<SequenceBuf<N>, SequenceError> {
        if self.len == 0 {
            return Err(SequenceError::NoSteps);
        }
        if self.len > N {
            return Err(SequenceError::TooManySteps);
        }

        // Saturating here and below, because a sum or a product that wrapped around could look
        // short enough.
        let mut loop_ms: u32 = 0;
        let mut last_color = Color::BLACK;
        // By index, because a `const fn` cannot use an iterator.
        let mut i = 0;
        while i < self.len {
            let step = self.steps[i];
            if step.duration_ms == 0 && step.transition.is_some() {
                return Err(SequenceError::ZeroDurationFade);
            }
            loop_ms = loop_ms.saturating_add(step.duration_ms);
            last_color = step.color;
            i += 1;
        }

        let (total_ms, ends) = match self.repeats {
            Some(0) => return Err(SequenceError::ZeroRepeatCount),
            Some(times) => {
                let total_ms = loop_ms.saturating_mul(times as u32);
                let ends = Ends::Finite {
                    total_ms,
                    start_color: or(self.start_color, Color::BLACK),
                    landing_color: or(self.landing_color, last_color),
                };
                (total_ms, ends)
            }
            None if self.start_color.is_some() => return Err(SequenceError::StartColorOnEndless),
            None if self.landing_color.is_some() => {
                return Err(SequenceError::LandingColorOnEndless);
            }
            None if loop_ms == 0 => return Err(SequenceError::ZeroLengthLoop),
            None => (loop_ms, Ends::Endless),
        };
        if total_ms > MAX_DURATION_MS {
            return Err(SequenceError::TooLong);
        }

        Ok(Sequence {
            len: self.len,
            loop_ms: match NonZeroU32::new(loop_ms) {
                Some(loop_ms) => loop_ms,
                None => NonZeroU32::MIN,
            },
            ends,
            steps: self.steps,
        })
    }

    /// Builds the sequence, and does not compile if it breaks a rule.
    ///
    /// The error says which:
    ///
    /// ```compile_fail
    /// use strip_sequencer::{Color, SequenceBuf, SequenceBuilder, Transition};
    ///
    /// // error: a fade must last at least 1 ms
    /// static JUMP: SequenceBuf<1> = SequenceBuilder::new()
    ///     .fade_to(Color::RED, 0, Transition::Linear)
    ///     .build_const();
    /// ```
    ///
    /// # Panics
    ///
    /// Panics if the sequence breaks a rule. Only in a `static` or a `const` is that a compile
    /// error, so call [`build()`](Self::build) anywhere else.
    // Makes the compile error point at the sequence alone, and not into this function as well.
    #[track_caller]
    pub const fn build_const(self) -> SequenceBuf<N> {
        match self.build() {
            Ok(sequence) => sequence,
            Err(error) => panic!("{}", error.message()),
        }
    }
}

/// `Option::unwrap_or()`, which is not a `const fn`.
const fn or(color: Option<Color>, default: Color) -> Color {
    match color {
        Some(color) => color,
        None => default,
    }
}

/// The rule that a sequence breaks.
///
/// Displayed, it is a sentence that says what the rule is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum SequenceError {
    /// There are no steps.
    NoSteps,
    /// There are more steps than the sequence has room for.
    TooManySteps,
    /// A fade lasts 0 ms. Only a hold may.
    ZeroDurationFade,
    /// The sequence plays 0 times. An endless one has no call to
    /// [`repeat()`](SequenceBuilder::repeat).
    ZeroRepeatCount,
    /// There is a start color, but the sequence is endless.
    StartColorOnEndless,
    /// There is a landing color, but the sequence is endless.
    LandingColorOnEndless,
    /// The sequence is endless, and all its steps last 0 ms.
    ZeroLengthLoop,
    /// All passes of a finite sequence, or one loop of an endless one, last more than 2^29 ms,
    /// which is about 6.2 days.
    TooLong,
}

impl SequenceError {
    const fn message(self) -> &'static str {
        match self {
            Self::NoSteps => "a sequence needs at least one step",
            Self::TooManySteps => "there are more steps than the sequence has room for",
            Self::ZeroDurationFade => "a fade must last at least 1 ms",
            Self::ZeroRepeatCount => {
                "a sequence must play at least once; for an endless one, leave out repeat()"
            }
            Self::StartColorOnEndless => {
                "an endless sequence has no start, so it takes no start_color()"
            }
            Self::LandingColorOnEndless => {
                "an endless sequence has no end, so it takes no landing_color()"
            }
            Self::ZeroLengthLoop => "an endless sequence must last at least 1 ms",
            Self::TooLong => "a sequence must last at most 2^29 ms, with all its repeats",
        }
    }
}

impl fmt::Display for SequenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for SequenceError {}
