//! The sequencer: the playhead, and whether it follows the clock.

use core::num::NonZeroU32;

use crate::builder::MAX_DURATION_MS;
use crate::color::Color;
use crate::fixed::wrap_64;
use crate::sample::{Hold, Sample};
use crate::sequence::{Ends, Sequence};

/// How far from 0 the playhead of a finite sequence goes.
///
/// No sequence lasts longer than 2^29 ms and no pixel lags by as much as 2^23 ms. So from the
/// top every pixel is still past the end, from the bottom every pixel is before the start, and
/// the lag can be subtracted from either in an `i32`.
///
/// Never stop at the end of the sequence instead: a pixel that lags would never get there, and
/// the sequencer does not know which segments show it.
const FURTHEST_MS: i64 = 1 << 30;

/// The loop that the playhead runs in with nothing loaded, which is as long as a loop can be.
const EMPTY_LOOP_MS: NonZeroU32 = NonZeroU32::new(MAX_DURATION_MS).unwrap();

/// Plays a sequence, by keeping the playhead: the place on the timeline that shows now.
///
/// The playhead follows the clock or stands still, and [`play()`](Self::play),
/// [`pause()`](Self::pause) and [`seek()`](Self::seek) change which. Every call can be made at any
/// time, and none can fail.
///
/// A sequencer reads no clock. The calls that depend on the time take `now`, a reading in
/// milliseconds, so sequencers that are given the same one stay in step. Any reading will do, and
/// a clock that steps back moves the animation back by as much.
///
/// [`load()`](Self::load) borrows a sequence that is a `static`. [`load_owned()`](Self::load_owned)
/// takes over one that was built at run time, and `S` is the room for it: a
/// [`SequenceBuf<N>`](crate::SequenceBuf), or [`NoStorage`] for a sequencer that only borrows.
///
/// A sequencer cannot be copied, because playing the copy would not show on the strip. Take a
/// reference to one in an array:
///
/// ```
/// # use strip_sequencer::Sequencer;
/// let mut seqs = [Sequencer::new(), Sequencer::new()];
/// let seq = &mut seqs[0];
/// seq.play(1000);
/// ```
///
/// Without the `&mut` it does not compile:
///
/// ```compile_fail
/// # use strip_sequencer::Sequencer;
/// let mut seqs = [Sequencer::new(), Sequencer::new()];
/// let mut seq = seqs[0];
/// seq.play(1000);
/// ```
#[derive(Debug)]
pub struct Sequencer<S = NoStorage> {
    slot: Slot<S>,
    state: State,
}

/// The room for an owned sequence in a [`Sequencer`] that only borrows, which is none.
///
/// It has no values, so such a sequencer cannot be given a sequence to own.
#[derive(Debug)]
pub enum NoStorage {}

impl AsRef<Sequence> for NoStorage {
    fn as_ref(&self) -> &Sequence {
        match *self {}
    }
}

/// What a sequencer has loaded.
#[derive(Debug)]
enum Slot<S> {
    Empty,
    Borrowed(&'static Sequence),
    Owned(S),
}

/// Whether the playhead follows the clock, with the one time that this takes.
///
/// Never store a playhead and move it along in every frame: it would fall behind with every frame
/// that comes late.
#[derive(Debug)]
enum State {
    /// It was at 0 when the clock read `origin`.
    Playing { origin: u64 },
    /// It is at `position`, which has 64 bits because an animation can be paused after any time.
    Standing { position: i64 },
}

impl Sequencer {
    /// Creates a sequencer that borrows its sequences, with nothing loaded.
    #[expect(
        clippy::new_without_default,
        reason = "`Default::default()` is not const, so it could not make a `static`"
    )]
    pub const fn new() -> Self {
        Self::with_storage()
    }
}

impl<S: AsRef<Sequence>> Sequencer<S> {
    /// Creates a sequencer with room to own a sequence, and nothing loaded.
    ///
    /// The type says how much room, as in `Sequencer::<SequenceBuf<2>>::with_storage()`.
    pub const fn with_storage() -> Self {
        Self {
            slot: Slot::Empty,
            state: State::Standing { position: 0 },
        }
    }

    /// Loads a sequence that is a `static`, with the playhead at 0 and standing still.
    ///
    /// It can have any number of steps, whatever room the sequencer has.
    pub fn load(&mut self, sequence: &'static Sequence) {
        self.slot = Slot::Borrowed(sequence);
        self.seek(0);
    }

    /// Loads a sequence that the sequencer then owns, with the playhead at 0 and standing still.
    pub fn load_owned(&mut self, sequence: S) {
        self.slot = Slot::Owned(sequence);
        self.seek(0);
    }

    /// Lets the playhead follow the clock from where it stands.
    ///
    /// If it does already, nothing changes.
    pub fn play(&mut self, now: u64) {
        if let State::Standing { position } = self.state {
            self.state = State::Playing {
                // The cast keeps the bits, so subtracting a negative position adds to `now`.
                origin: now.wrapping_sub(position as u64),
            };
        }
    }

    /// Stops the playhead where it is.
    ///
    /// If it stands still already, nothing changes.
    pub fn pause(&mut self, now: u64) {
        self.state = State::Standing {
            position: self.position(now),
        };
    }

    /// Moves the playhead to `playhead_ms`, where it stands still until the next
    /// [`play()`](Self::play).
    pub fn seek(&mut self, playhead_ms: i32) {
        self.state = State::Standing {
            position: playhead_ms.into(),
        };
    }

    /// Returns whether the playhead follows the clock.
    ///
    /// It still does when a finite sequence has ended.
    pub fn is_playing(&self) -> bool {
        matches!(self.state, State::Playing { .. })
    }

    /// Returns where the playhead is, in milliseconds.
    ///
    /// In an endless sequence that is the place within the loop. In a finite one it is below 0
    /// before the start and goes on after the end, up to 2^30 ms in either direction, which is
    /// about 12.4 days.
    ///
    /// With nothing loaded it runs in a loop of 2^29 ms, so a function that draws from the time
    /// alone needs no sequence.
    pub fn playhead(&self, now: u64) -> i32 {
        let position = self.position(now);
        let loop_ms = match self.sequence() {
            Some(Sequence {
                ends: Ends::Finite { .. },
                ..
            }) => return position.clamp(-FURTHEST_MS, FURTHEST_MS) as i32,
            Some(sequence) => sequence.loop_ms,
            None => EMPTY_LOOP_MS,
        };
        wrap_64(position, loop_ms) as i32
    }

    /// Returns the color at the playhead, before brightness and gamma, and how long it stays.
    ///
    /// While the playhead stands still, that is forever. With nothing loaded the color is black.
    pub fn sample(&self, now: u64) -> Sample {
        let Some(sequence) = self.sequence() else {
            return Sample {
                color: Color::BLACK,
                hold: Hold::Forever,
            };
        };
        let mut sample = sequence.at(self.playhead(now));
        // The sequence answers as if the playhead were moving.
        if !self.is_playing() {
            sample.hold = Hold::Forever;
        }
        sample
    }

    /// The playhead before it is brought into the range of an `i32`.
    fn position(&self, now: u64) -> i64 {
        match self.state {
            // A `now` before the origin wraps, and the cast makes that a position below 0.
            State::Playing { origin } => now.wrapping_sub(origin) as i64,
            State::Standing { position } => position,
        }
    }

    fn sequence(&self) -> Option<&Sequence> {
        match &self.slot {
            Slot::Empty => None,
            Slot::Borrowed(sequence) => Some(sequence),
            Slot::Owned(sequence) => Some(sequence.as_ref()),
        }
    }
}
