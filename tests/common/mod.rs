//! What the test files share.

use strip_sequencer::Color;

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
