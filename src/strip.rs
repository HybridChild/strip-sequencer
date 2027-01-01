//! The strip: the list of segments, and the frame.

use core::fmt;

use crate::sample::Hold;
use crate::segment::Segment;
use crate::sequence::{Ends, Sequence};
use crate::sequencer::Sequencer;

/// Fills the room that a strip does not use, and is never read.
const UNUSED_SEGMENT: Segment = Segment::new(0..0, 0);

/// Draws segments into the pixels of an LED strip, and says when the picture next changes.
///
/// `PIXELS` is the number of pixels, at most 65535. `SEGMENTS` is how many segments there is room
/// for, which is 4 if you leave it out.
///
/// A strip holds its segments and a brightness. The pixels and the sequencers are yours, and
/// [`render()`](Self::render) borrows them for one frame:
///
/// ```
/// use strip_sequencer::{
///     Color, Hold, Segment, SequenceBuf, SequenceBuilder, Sequencer, Strip, Transition,
/// };
///
/// static WIPE: SequenceBuf<1> = SequenceBuilder::new()
///     .fade_to(Color::GREEN, 200, Transition::Linear)
///     .repeat(1)
///     .build_const();
///
/// const MAIN: usize = 0; // The place of the sequencer in its array.
///
/// let mut pixels = [[0; 3]; 30]; // Red, green and blue.
/// let mut seqs = [Sequencer::new()];
/// let mut strip: Strip<30> = Strip::new();
///
/// seqs[MAIN].load(&WIPE);
/// seqs[MAIN].play(1000);
/// strip.add(Segment::new(0..30, MAIN).pixel_delay_ms(30)).unwrap();
///
/// // 300 ms later the first pixels are green, and the last ones still wait.
/// let hold = strip.render(&mut pixels, &seqs, 1300);
/// assert_eq!(pixels[3], [0, 255, 0]);
/// assert_eq!(pixels[10], [0, 0, 0]);
/// assert_eq!(hold, Hold::Changing);
/// ```
///
/// A strip cannot be copied, because a segment that is added to the copy would not show. This
/// does not compile:
///
/// ```compile_fail
/// # use strip_sequencer::{Segment, Sequencer, Strip};
/// # let mut pixels = [[0; 3]; 30];
/// # let seqs = [Sequencer::new()];
/// let mut strip: Strip<30> = Strip::new();
/// let mut copy = strip;
/// copy.add(Segment::new(0..30, 0)).unwrap();
/// strip.render(&mut pixels, &seqs, 1000);
/// ```
#[derive(Debug)]
pub struct Strip<const PIXELS: usize, const SEGMENTS: usize = 4> {
    /// In the order of painting.
    segments: [Segment; SEGMENTS],
    /// How many of `segments` are in use.
    len: usize,
    brightness: u8,
}

impl<const PIXELS: usize, const SEGMENTS: usize> Strip<PIXELS, SEGMENTS> {
    /// Creates a strip with no segments, at full brightness.
    ///
    /// One of more than 65535 pixels does not compile:
    ///
    /// ```compile_fail
    /// # use strip_sequencer::Strip;
    /// // error: a strip has at most 65535 pixels
    /// let strip: Strip<65536> = Strip::new();
    /// ```
    #[expect(
        clippy::new_without_default,
        reason = "`Default::default()` is not const, so it could not make a `static`"
    )]
    pub const fn new() -> Self {
        const {
            assert!(
                PIXELS <= u16::MAX as usize,
                "a strip has at most 65535 pixels"
            );
        }
        Self {
            segments: [UNUSED_SEGMENT; SEGMENTS],
            len: 0,
            brightness: u8::MAX,
        }
    }

    /// Adds a segment on top of the others: where they overlap, it covers them.
    ///
    /// # Errors
    ///
    /// Returns [`StripFull`] if there are `SEGMENTS` of them already.
    pub fn add(&mut self, segment: Segment) -> Result<(), StripFull> {
        let slot = self.segments.get_mut(self.len).ok_or(StripFull)?;
        *slot = segment;
        self.len += 1;
        Ok(())
    }

    /// Removes every segment that shows this sequencer, if there are any.
    ///
    /// To change a segment, remove it and add another. The animation carries on, because the
    /// playhead is in the sequencer, but the new segment goes on top.
    pub fn remove(&mut self, sequencer: usize) {
        // Never move them down within the array: a copy whose ends may overlap links `memmove()`,
        // which is 1.3 KB. This takes a `memcpy()`, which nearly every program has already.
        let (segments, len) = (self.segments, self.len);
        self.len = 0;
        for &segment in segments.iter().take(len) {
            if segment.sequencer != sequencer {
                // There is room, because they all fitted before.
                let _ = self.add(segment);
            }
        }
    }

    /// Removes every segment. The brightness stays.
    pub fn remove_all(&mut self) {
        self.len = 0;
    }

    /// Dims the whole strip, from black at 0 to full brightness at 255.
    ///
    /// It is even to the eye, so 128 looks about half as bright as 255.
    pub fn set_brightness(&mut self, level: u8) {
        self.brightness = level;
    }

    /// Returns whether a sequencer has finished here: it is playing a finite sequence, and every
    /// pixel that shows it has landed.
    ///
    /// With a pixel delay that is later than the end of the sequence. A pixel that a
    /// [`ColorFn`](crate::ColorFn) draws has landed when its hold is [`Hold::Forever`]. Pixels past
    /// the end of the strip are not waited for.
    ///
    /// It is false for a sequencer that stands still or that no segment shows. The strip never
    /// removes a segment that has finished, which goes on showing its landing color.
    pub fn finished<S: AsRef<Sequence>>(
        &self,
        sequencer: usize,
        sequencers: &[Sequencer<S>],
        now: u64,
    ) -> bool {
        let Some(seq) = sequencers.get(sequencer) else {
            return false;
        };
        let sequence = seq.sequence();
        let is_finite = sequence.is_some_and(|s| matches!(s.ends, Ends::Finite { .. }));
        // Never ask the pixels alone. They also hold forever where a sequencer was moved past the
        // end and stands there on purpose, or where a `ColorFn` draws a picture that never changes.
        if !is_finite || !seq.is_playing() {
            return false;
        }

        let playhead_ms = seq.playhead(now);
        let mut segments = self
            .segments()
            .iter()
            .filter(|segment| segment.sequencer == sequencer)
            .peekable();
        segments.peek().is_some()
            && segments.all(|segment| segment.has_landed(sequence, playhead_ms, PIXELS))
    }

    /// Draws the picture for this moment into the pixels, and returns how long it stays as it is.
    ///
    /// A pixel is `[u8; 3]` or `[u8; 4]`: red, green, blue, and white if there is a fourth byte.
    /// One that no segment covers is black. A segment whose sequencer is not in the array is not
    /// drawn.
    ///
    /// The picture stays until the hold has passed, or until something changes the strip or a
    /// sequencer, so render again after any such call.
    ///
    /// Pixels of any other size do not compile:
    ///
    /// ```compile_fail
    /// # use strip_sequencer::{Sequencer, Strip};
    /// # let seqs = [Sequencer::new()];
    /// # let strip: Strip<30> = Strip::new();
    /// // error: a pixel has 3 bytes, or 4 with white
    /// let mut pixels = [[0; 2]; 30];
    /// strip.render(&mut pixels, &seqs, 1000);
    /// ```
    pub fn render<S: AsRef<Sequence>, const C: usize>(
        &self,
        pixels: &mut [[u8; C]; PIXELS],
        sequencers: &[Sequencer<S>],
        now: u64,
    ) -> Hold {
        const { assert!(C == 3 || C == 4, "a pixel has 3 bytes, or 4 with white") };

        pixels.fill([0; C]);
        let mut hold = Hold::Forever;
        for segment in self.segments() {
            if let Some(seq) = sequencers.get(segment.sequencer) {
                hold = hold.min(segment.draw(pixels, seq, self.brightness, now));
            }
        }
        hold
    }

    /// The segments in use, in the order of painting.
    ///
    /// There are never more than there is room for, so the fallback is never taken. It links
    /// less than the panic of `[..self.len]`.
    fn segments(&self) -> &[Segment] {
        self.segments.get(..self.len).unwrap_or_default()
    }
}

/// The error of [`Strip::add()`] when there is no room for another segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct StripFull;

impl fmt::Display for StripFull {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the strip has no room for the segment")
    }
}

impl core::error::Error for StripFull {}
