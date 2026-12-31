//! What the test files share.

// Each file compiles this for itself, and uses only a part of it.
#![allow(dead_code)]

use strip_sequencer::{Color, Segment, SequenceBuf, SequenceBuilder, Sequencer, Strip};

/// The red, green, blue and white of a color. Its channels are private, so they are read from
/// its `Debug` output.
pub fn channels(color: Color) -> [u16; 4] {
    let text = format!("{color:?}");
    let mut numbers = text
        .split(|c: char| !c.is_ascii_digit())
        .filter(|number| !number.is_empty())
        .map(|number| number.parse().unwrap());
    let channels = std::array::from_fn(|_| numbers.next().unwrap());
    assert_eq!(numbers.next(), None, "{text} has more than four numbers");
    channels
}

/// What a pixel of four bytes holds when it shows `color` at this brightness.
pub fn drawn(color: Color, brightness: u8) -> [u8; 4] {
    let mut seq = Sequencer::<SequenceBuf<1>>::with_storage();
    seq.load_owned(SequenceBuilder::new().hold(color, 1).build().unwrap());
    let mut strip: Strip<1> = Strip::new();
    strip.add(Segment::new(0..1, 0)).unwrap();
    strip.set_brightness(brightness);

    let mut pixels = [[0; 4]];
    strip.render(&mut pixels, &[seq], 0);
    pixels[0]
}
