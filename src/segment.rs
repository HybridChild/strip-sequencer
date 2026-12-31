//! A run of pixels: where each of them looks on the timeline, and what it shows.

use core::ops::Range;

use crate::sample::{Hold, Sample};
use crate::sequence::Sequence;
use crate::sequencer::Sequencer;

/// The furthest that a pixel can lag, about 2.3 hours.
///
/// The pixel loop works out a lag in 1/256 ms, and this is the longest that still fits an `i32`.
/// The setters of a segment clamp to it, so that the loop has nothing to check.
const MAX_LAG_MS: u32 = i32::MAX as u32 / 256;

/// A function that draws the pixels of a segment in place of its sequence.
///
/// It is asked for each pixel in each frame, and gets the playhead of that pixel, with its lag
/// already subtracted, the index of the pixel in the segment, and the number of pixels in the
/// segment. The strip applies brightness and gamma to the color that it returns.
///
/// The hold it returns is a promise, because the device sleeps on it: a color that changes sooner
/// is seen late. When in doubt, return [`Hold::Changing`]. [`Hold::Forever`] is for a color that
/// never changes again, and not for a sequencer that stands still, which the strip handles by
/// itself.
///
/// The same arguments have to give the same color, so it can keep settings in a `static`, but no
/// state. For something that looks random, it can use [`hash()`].
pub type ColorFn = fn(playhead_ms: i32, index: u16, count: u16) -> Sample;

/// Returns a number that looks random, and is always the same for the same `x`.
///
/// Every bit of it is as good as any other, so `hash(index.into()) % span` scatters pixels evenly.
/// No two numbers have the same hash, and the hash of 0 is 0.
// This is lowbias32, by Chris Wellons. Never replace it with a multiplication by a large constant:
// the remainder of that moves by nearly the same amount from one `x` to the next, so pixels that
// should flash at random would flash one after the other.
pub const fn hash(x: u32) -> u32 {
    let x = (x ^ (x >> 16)).wrapping_mul(0x7FEB_352D);
    let x = (x ^ (x >> 15)).wrapping_mul(0x846C_A68B);
    x ^ (x >> 16)
}

/// A run of pixels that shows a sequencer.
///
/// A pixel delay lets each pixel lag the one before it, which is how an animation travels along
/// the strip. [`pixel_delay_ms()`](Self::pixel_delay_ms) and [`spread_ms()`](Self::spread_ms) are
/// two ways to set it, and the last call counts. Without one, all pixels are in step.
///
/// A segment is only a description, and [`Strip::add()`](crate::Strip::add) puts it on a strip:
///
/// ```
/// # use strip_sequencer::{Segment, Strip};
/// const MAIN: usize = 0;
///
/// let mut strip: Strip<30> = Strip::new();
/// strip.add(Segment::new(0..30, MAIN).pixel_delay_ms(16)).unwrap();
/// ```
#[derive(Debug, Clone, Copy)]
#[must_use = "a segment shows nothing until it is added to a strip"]
pub struct Segment {
    first: u16,
    count: u16,
    /// The place of its sequencer in the array that the application hands to the strip.
    pub(crate) sequencer: usize,
    /// How far each pixel lags the one before it, in 1/256 ms. Below 0, how far each lags the
    /// one after it.
    delay_q8: i32,
    color_fn: Option<ColorFn>,
}

impl Segment {
    /// Creates a segment that shows a sequencer on a range of pixels, all in step.
    ///
    /// `sequencer` is its place in the array that [`Strip::render()`](crate::Strip::render) is
    /// handed.
    ///
    /// Pixels past the end of the strip are not drawn. A range that is empty or reversed has no
    /// pixels.
    pub const fn new(pixels: Range<usize>, sequencer: usize) -> Self {
        // No strip is longer than 65535 pixels, so what is cut off here would never show.
        Self {
            first: saturate(pixels.start),
            count: saturate(pixels.end.saturating_sub(pixels.start)),
            sequencer,
            delay_q8: 0,
            color_fn: None,
        }
    }

    /// Makes each pixel lag the one before it by `ms`, so an animation moves equally fast on a
    /// segment of any length.
    ///
    /// Below 0 it is the mirror image: the last pixel leads and the first lags the most, so the
    /// animation starts from the other end and takes as long.
    ///
    /// A delay is clamped where the furthest pixel would lag by more than 2.3 hours.
    pub const fn pixel_delay_ms(mut self, ms: i32) -> Self {
        let gaps = if self.count > 1 {
            self.count as u32 - 1
        } else {
            1
        };
        self.delay_q8 = with_sign_of(ms, min(ms.unsigned_abs(), MAX_LAG_MS / gaps) * 256);
        self
    }

    /// Divides `total_ms` evenly between the pixels, so a loop of that length shows exactly once
    /// on a segment of any length.
    ///
    /// On a ring it joins up without a seam, because the share of each pixel is kept to 1/256 ms.
    /// Below 0 it is the mirror image, as with [`pixel_delay_ms()`](Self::pixel_delay_ms).
    ///
    /// A total of more than 2.3 hours is clamped.
    pub const fn spread_ms(mut self, total_ms: i32) -> Self {
        if self.count == 0 {
            return self;
        }
        let count = self.count as u32;
        // Rounded to the nearest, which can add half a unit for each pixel. The furthest lag still
        // fits an `i32`, because the last pixel lags by one share less than the total. At the
        // clamp a share is at least 32768 units, and the rounding adds at most 32767.
        let total_q8 = min(total_ms.unsigned_abs(), MAX_LAG_MS) * 256;
        self.delay_q8 = with_sign_of(total_ms, (total_q8 + count / 2) / count);
        self
    }

    /// Draws with a function in place of the sequence. The pixel delay applies all the same.
    pub const fn color_fn(mut self, color_fn: ColorFn) -> Self {
        self.color_fn = Some(color_fn);
        self
    }

    /// Draws the segment into the pixels of a strip, and returns how long it stays as it is.
    pub(crate) fn draw<S: AsRef<Sequence>, const C: usize>(
        &self,
        strip: &mut [[u8; C]],
        seq: &Sequencer<S>,
        brightness: u8,
        now: u64,
    ) -> Hold {
        let sequence = seq.sequence();
        let playhead_ms = seq.playhead(now);
        let mut hold = Hold::Forever;

        let pixels = strip.get_mut(self.first.into()..).unwrap_or_default();
        for (index, pixel) in (0..self.count).zip(pixels) {
            let sample = self.sample(sequence, playhead_ms, index);
            *pixel = sample.color.to_bytes(brightness);
            hold = hold.min(sample.hold);
        }

        // A sequence and a `ColorFn` answer as if the playhead were moving.
        if seq.is_playing() {
            hold
        } else {
            Hold::Forever
        }
    }

    /// Returns whether every pixel holds forever, on a strip of `strip_len` pixels.
    ///
    /// Never wait for a pixel past the end of the strip. [`draw()`](Self::draw) does not see it
    /// either, so once the others had landed the hold would be forever, and a frame loop that
    /// sleeps on that would never find the segment finished.
    pub(crate) fn has_landed(
        &self,
        sequence: Option<&Sequence>,
        playhead_ms: i32,
        strip_len: usize,
    ) -> bool {
        (0..self.count)
            .take(strip_len.saturating_sub(self.first.into()))
            .all(|index| self.sample(sequence, playhead_ms, index).hold == Hold::Forever)
    }

    /// Returns what one pixel shows, for an `index` below the count.
    fn sample(&self, sequence: Option<&Sequence>, playhead_ms: i32, index: u16) -> Sample {
        // Never multiply a negative delay by the index: every pixel but the first would look ahead
        // of the playhead. The last one leads, so the distance is counted from there.
        let from_leader = if self.delay_q8 < 0 {
            self.count - 1 - index
        } else {
            index
        };
        // The setters keep the product within an `i32`, so the lag is at most `MAX_LAG_MS`. The
        // playhead of a sequencer leaves room for that much below it.
        let lag_ms = (u32::from(from_leader) * self.delay_q8.unsigned_abs()) >> 8;
        let playhead_ms = playhead_ms - lag_ms as i32;

        match (self.color_fn, sequence) {
            (Some(color_fn), _) => color_fn(playhead_ms, index, self.count),
            (None, Some(sequence)) => sequence.at(playhead_ms),
            (None, None) => Sample::NOTHING,
        }
    }
}

/// Returns `n`, or 65535 if it is larger.
const fn saturate(n: usize) -> u16 {
    if n > u16::MAX as usize {
        u16::MAX
    } else {
        n as u16
    }
}

/// `Ord::min()`, which is not a `const fn`.
const fn min(a: u32, b: u32) -> u32 {
    if a < b { a } else { b }
}

/// Returns `magnitude`, or its negative if `sign` is below 0.
const fn with_sign_of(sign: i32, magnitude: u32) -> i32 {
    if sign < 0 {
        -(magnitude as i32)
    } else {
        magnitude as i32
    }
}
