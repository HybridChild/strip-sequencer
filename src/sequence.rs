//! The description of an animation, and the lookup that every frame is made of.

use core::num::NonZeroU32;
use core::ops::Deref;

use crate::color::Color;
use crate::fixed::wrap;
use crate::sample::{Hold, Sample};
use crate::transition::Transition;

/// One step of a sequence, which is a hold or a fade.
#[derive(Debug, Clone, Copy)]
pub struct Step {
    /// What a hold shows, or what a fade arrives at when it ends.
    pub(crate) color: Color,
    /// At least 1 for a fade.
    pub(crate) duration_ms: u32,
    /// The curve of a fade. A hold has none, because it jumps to its color.
    pub(crate) transition: Option<Transition>,
}

/// What is on either side of the steps.
#[derive(Debug)]
pub(crate) enum Ends {
    /// The steps again, since the timeline is a ring.
    Endless,
    /// A color on each side, since the timeline is a line.
    Finite {
        /// The duration of all passes together.
        total_ms: u32,
        start_color: Color,
        landing_color: Color,
    },
}

/// The description of an animation: what color is where on a timeline.
///
/// It holds no state, so it can sit in flash, and any number of sequencers can play it at once.
/// A [`SequenceBuilder`](crate::SequenceBuilder) makes one.
///
/// The type comes in two forms, as an array and a slice do. [`SequenceBuf<N>`] has room for `N`
/// steps, and is what the builder returns. `Sequence`, with its default parameter, is the same
/// with the room left out of its type, and is what plays and draws a sequence. A
/// `&SequenceBuf<N>` converts to a `&Sequence`, so a function that takes a sequence of any size
/// takes that.
// Only the builder makes one, so every rule it checks holds in here, and nothing below checks it
// again.
#[derive(Debug)]
pub struct Sequence<S: ?Sized = [Step]> {
    /// How many of `steps` are in use, which is at least 1.
    pub(crate) len: usize,
    /// The durations of the steps added up. It is stored because every pixel of every frame
    /// needs it. A finite sequence of 0 ms has 1 here, which is never read, because such a
    /// sequence has landed at every playhead from 0 on.
    pub(crate) loop_ms: NonZeroU32,
    pub(crate) ends: Ends,
    /// Last, so that the array can become a slice.
    pub(crate) steps: S,
}

/// A [`Sequence`] with room for `N` steps.
///
/// It can have fewer, which changes nothing but its size.
pub type SequenceBuf<const N: usize> = Sequence<[Step; N]>;

impl<const N: usize> Deref for SequenceBuf<N> {
    type Target = Sequence;

    fn deref(&self) -> &Sequence {
        self
    }
}

impl<const N: usize> AsRef<Sequence> for SequenceBuf<N> {
    fn as_ref(&self) -> &Sequence {
        self
    }
}

// Only for the form without a size, so that a program with sequences of several sizes carries one
// copy of the lookup.
impl Sequence {
    /// Returns what shows at `playhead_ms`, and how long it stays.
    ///
    /// Every playhead has an answer. An endless sequence starts over at its end, and goes on
    /// before 0 in the same way. A finite one shows its start color before 0, with a hold until
    /// it starts, and its landing color from its end on, forever.
    pub fn at(&self, playhead_ms: i32) -> Sample {
        let last_color = self
            .steps()
            .last()
            .map_or(&Color::BLACK, |step| &step.color);

        // How far into its pass the playhead is, and what the first step fades from. Only the
        // first pass of a finite sequence begins at the start color. Every other pass begins
        // where the one before it ended. `from` is a reference, or every pixel would copy a color
        // out of each step that it passes.
        let (mut elapsed, mut from) = match &self.ends {
            Ends::Endless => (wrap(playhead_ms, self.loop_ms), last_color),
            Ends::Finite {
                total_ms,
                start_color,
                landing_color,
            } => {
                let distance = playhead_ms.unsigned_abs();
                if playhead_ms < 0 {
                    return Sample {
                        color: *start_color,
                        hold: Hold::for_ms(distance),
                    };
                }
                if distance >= *total_ms {
                    return Sample {
                        color: *landing_color,
                        hold: Hold::Forever,
                    };
                }
                if distance < self.loop_ms.get() {
                    (distance, start_color)
                } else {
                    (distance % self.loop_ms, last_color)
                }
            }
        };

        for step in self.steps() {
            if elapsed < step.duration_ms {
                return match step.transition {
                    None => Sample {
                        color: step.color,
                        hold: Hold::for_ms(step.duration_ms - elapsed),
                    },
                    Some(transition) => Sample {
                        color: Color::blend(
                            from,
                            &step.color,
                            transition.ease(progress(elapsed, step.duration_ms)),
                        ),
                        hold: Hold::Changing,
                    },
                };
            }
            // Also past a step of 0 ms, which is never shown, but is what the next fades from.
            elapsed -= step.duration_ms;
            from = &step.color;
        }

        // Never reached, because `elapsed` started below the sum of the durations.
        Sample {
            color: *from,
            hold: Hold::Changing,
        }
    }

    /// The steps in use.
    ///
    /// There are never more than there is room for, so the fallback is never taken. It links
    /// less than the panic of `[..self.len]`.
    fn steps(&self) -> &[Step] {
        self.steps.get(..self.len).unwrap_or_default()
    }
}

/// Returns how far through a fade `elapsed` is, from 0 to 65535, for an `elapsed` below
/// `duration`.
///
/// Above 65536 ms the product would not fit a `u32`, and a 64-bit division is a library call for
/// every fading pixel. So both are halved until it fits. That leaves at least 32768 steps from
/// one color to the next, which is far more than the eye or the 8 bits of a pixel can tell apart.
fn progress(mut elapsed: u32, mut duration: u32) -> u16 {
    while duration > 65536 {
        elapsed >>= 1;
        duration >>= 1;
    }
    // `duration` is above `elapsed` and so never 0, but only this keeps a panic from being linked.
    NonZeroU32::new(duration).map_or(0, |duration| (elapsed * 65535 / duration) as u16)
}
