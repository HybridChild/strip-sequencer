mod common;

use common::drawn;
use std::array;
use std::error::Error;
use std::ops::Range;
use strip_sequencer::{
    Color, Hold, Sample, Segment, Sequence, SequenceBuf, SequenceBuilder, Sequencer, Strip,
    StripFull, Transition,
};

const PIXELS: usize = 10;

const BLACK: [u8; 3] = [0, 0, 0];
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];

static STEADY_RED: SequenceBuf<1> = SequenceBuilder::new().hold(Color::RED, 1000).build_const();

static STEADY_GREEN: SequenceBuf<1> = SequenceBuilder::new()
    .hold(Color::GREEN, 1000)
    .build_const();

static STEADY_BLUE: SequenceBuf<1> = SequenceBuilder::new().hold(Color::BLUE, 1000).build_const();

/// A hold that counts down.
static RED_THEN_BLUE: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RED, 1000)
    .hold(Color::BLUE, 1000)
    .build_const();

/// Always in the middle of a fade.
static BREATHE: SequenceBuf<2> = SequenceBuilder::new()
    .fade_to(Color::RGB_WHITE, 1000, Transition::Linear)
    .fade_to(Color::BLACK, 1000, Transition::Linear)
    .build_const();

/// Finite, and over after 100 ms.
static FLASH: SequenceBuf<1> = SequenceBuilder::new()
    .hold(Color::GREEN, 100)
    .repeat(1)
    .build_const();

/// Sequencers that each play one of `sequences` since 0.
fn playing<const N: usize>(sequences: [&'static Sequence; N]) -> [Sequencer; N] {
    sequences.map(|sequence| {
        let mut seq = Sequencer::new();
        seq.load(sequence);
        seq.play(0);
        seq
    })
}

/// Draws the strip, over pixels that were all lit before.
fn draw<const SEGMENTS: usize>(
    strip: &Strip<PIXELS, SEGMENTS>,
    seqs: &[Sequencer],
    now: u64,
) -> ([[u8; 3]; PIXELS], Hold) {
    let mut pixels = [[0xEE; 3]; PIXELS];
    let hold = strip.render(&mut pixels, seqs, now);
    (pixels, hold)
}

/// How many more segments the strip takes. A strip does not say how many it holds, so this
/// fills it and takes the filling out again.
fn room<const SEGMENTS: usize>(strip: &mut Strip<PIXELS, SEGMENTS>) -> usize {
    const FILLING: usize = usize::MAX;
    let mut room = 0;
    while strip.add(Segment::new(0..0, FILLING)).is_ok() {
        room += 1;
    }
    strip.remove(FILLING);
    room
}

// The list

#[test]
fn an_empty_strip_is_black_and_never_changes() {
    let strip: Strip<PIXELS> = Strip::new();
    assert_eq!(draw(&strip, &[], 0), ([BLACK; PIXELS], Hold::Forever));
}

#[test]
fn a_strip_takes_4_segments_or_as_many_as_its_type_says() {
    let mut strip: Strip<PIXELS> = Strip::new();
    assert_eq!(room(&mut strip), 4);
    let mut strip: Strip<PIXELS, 1> = Strip::new();
    assert_eq!(room(&mut strip), 1);
    let mut strip: Strip<PIXELS, 0> = Strip::new();
    assert_eq!(room(&mut strip), 0);
}

#[test]
fn a_full_strip_refuses_a_segment_until_one_is_removed() {
    let mut strip: Strip<PIXELS> = Strip::new();
    for sequencer in 0..4 {
        assert_eq!(strip.add(Segment::new(0..PIXELS, sequencer)), Ok(()));
    }
    assert_eq!(strip.add(Segment::new(0..PIXELS, 4)), Err(StripFull));

    strip.remove(4); // The one that was refused, so it is not there.
    assert_eq!(room(&mut strip), 0);
    strip.remove(0);
    assert_eq!(room(&mut strip), 1);
    strip.remove(0); // It is gone already.
    assert_eq!(room(&mut strip), 1);
}

#[test]
fn a_full_strip_is_explained() {
    let error: &dyn Error = &StripFull;
    assert_eq!(error.to_string(), "the strip has no room for the segment");
}

#[test]
fn removing_a_sequencer_removes_all_its_segments_and_keeps_the_rest_in_order() {
    const SHARED: usize = 0;
    const LOWER: usize = 1;
    const UPPER: usize = 2;
    let seqs = playing([&STEADY_RED, &STEADY_GREEN, &STEADY_BLUE]);

    // The first and the third go, so one of those that stay moves down one place, and the other
    // two.
    let mut strip: Strip<PIXELS> = Strip::new();
    strip.add(Segment::new(0..PIXELS, SHARED)).unwrap();
    strip.add(Segment::new(0..6, LOWER)).unwrap();
    strip.add(Segment::new(4..6, SHARED)).unwrap();
    strip.add(Segment::new(3..7, UPPER)).unwrap();
    strip.remove(SHARED);

    assert_eq!(room(&mut strip), 2);
    let (pixels, _) = draw(&strip, &seqs, 0);
    assert_eq!(pixels[..3], [GREEN; 3]);
    assert_eq!(pixels[3..7], [BLUE; 4]);
    assert_eq!(pixels[7..], [BLACK; 3]);
}

#[test]
fn removing_everything_leaves_the_brightness() {
    let seqs = playing([&STEADY_RED]);
    let mut strip: Strip<PIXELS> = Strip::new();
    strip.set_brightness(100);
    for _ in 0..4 {
        strip.add(Segment::new(0..PIXELS, 0)).unwrap();
    }

    strip.remove_all();
    assert_eq!(room(&mut strip), 4);
    assert_eq!(draw(&strip, &seqs, 0), ([BLACK; PIXELS], Hold::Forever));
    strip.remove_all(); // There is nothing to remove.
    assert_eq!(room(&mut strip), 4);

    strip.add(Segment::new(0..PIXELS, 0)).unwrap();
    let [r, g, b, _] = drawn(Color::RED, 100);
    assert_eq!(draw(&strip, &seqs, 0).0, [[r, g, b]; PIXELS]);
}

// The ends of the strip

#[test]
fn a_segment_that_runs_past_the_end_shows_and_waits_for_its_visible_pixels_only() {
    // The last pixel leads, and it is one of the four past the end. At 900 ms the visible ones
    // look at 200 to 500, so the next change is in 500 ms. Past the end it is in 100 ms.
    let seqs = playing([&RED_THEN_BLUE]);
    let mut strip: Strip<PIXELS> = Strip::new();
    strip
        .add(Segment::new(6..14, 0).pixel_delay_ms(-100))
        .unwrap();

    let (pixels, hold) = draw(&strip, &seqs, 900);
    assert_eq!(pixels[..6], [BLACK; 6]);
    assert_eq!(pixels[6..], [RED; 4]);
    assert_eq!(hold, Hold::for_ms(500));
}

#[test]
fn a_range_with_no_pixel_on_the_strip_draws_nothing_and_never_changes() {
    let range = |start, end| Range { start, end };
    let seqs = playing([&BREATHE]);

    for pixels in [
        range(4, 4),
        range(7, 3),
        range(usize::MAX, 0),
        range(PIXELS, PIXELS + 3),
        range(PIXELS + 1, PIXELS + 4),
        // These start or end where 16 bits have run out, which must not bring them back.
        range(65_535, 65_538),
        range(65_536, 65_546),
        range(65_538, 65_540),
        range(usize::MAX - 3, usize::MAX),
    ] {
        let mut strip: Strip<PIXELS> = Strip::new();
        strip
            .add(Segment::new(pixels.clone(), 0).spread_ms(100))
            .unwrap();
        let expected = ([BLACK; PIXELS], Hold::Forever);
        assert_eq!(draw(&strip, &seqs, 500), expected, "{pixels:?}");
    }
}

#[test]
fn a_range_longer_than_any_strip_shows_to_the_end_of_this_one() {
    let seqs = playing([&STEADY_RED]);
    for end in [65_535, 65_536, 65_538, 100_000, usize::MAX] {
        let mut strip: Strip<PIXELS> = Strip::new();
        strip.add(Segment::new(1..end, 0)).unwrap();
        let (pixels, _) = draw(&strip, &seqs, 0);
        assert_eq!(pixels[0], BLACK, "1..{end}");
        assert_eq!(pixels[1..], [RED; 9], "1..{end}");
    }
}

// The frame

#[test]
fn a_later_segment_covers_an_earlier_one() {
    let seqs = playing([&STEADY_RED, &STEADY_GREEN]);
    let below = Segment::new(0..PIXELS, 0);
    let above = Segment::new(3..7, 1);

    let mut strip: Strip<PIXELS> = Strip::new();
    strip.add(below).unwrap();
    strip.add(above).unwrap();
    let (pixels, _) = draw(&strip, &seqs, 10);
    assert_eq!(pixels[..3], [RED; 3]);
    assert_eq!(pixels[3..7], [GREEN; 4]);
    assert_eq!(pixels[7..], [RED; 3]);

    let mut strip: Strip<PIXELS> = Strip::new();
    strip.add(above).unwrap();
    strip.add(below).unwrap();
    assert_eq!(draw(&strip, &seqs, 10).0, [RED; PIXELS]);
}

#[test]
fn the_hold_is_the_smallest_of_all_pixels() {
    // At 50 ms, pixel 0 has 950 ms of red left. The others are 100 ms apart in the blue of the
    // loop before, and pixel 1 is the closest to its end.
    let seqs = playing([&RED_THEN_BLUE]);
    let mut strip: Strip<PIXELS> = Strip::new();
    strip
        .add(Segment::new(0..5, 0).pixel_delay_ms(100))
        .unwrap();
    assert_eq!(draw(&strip, &seqs, 50).1, Hold::for_ms(50));
}

#[test]
fn the_hold_is_the_smallest_of_all_segments() {
    let mut seqs = playing([&RED_THEN_BLUE, &RED_THEN_BLUE]);
    seqs[1].seek(400);
    seqs[1].play(0);
    let changes_in_700 = Segment::new(0..5, 0);
    let changes_in_300 = Segment::new(5..10, 1);

    for segments in [
        [changes_in_700, changes_in_300],
        [changes_in_300, changes_in_700],
    ] {
        let mut strip: Strip<PIXELS> = Strip::new();
        for segment in segments {
            strip.add(segment).unwrap();
        }
        assert_eq!(draw(&strip, &seqs, 300).1, Hold::for_ms(300));
    }
}

#[test]
fn a_segment_whose_sequencer_is_not_in_the_array_is_not_drawn() {
    let seqs = playing([&FLASH]);
    let mut strip: Strip<PIXELS> = Strip::new();
    strip.add(Segment::new(0..PIXELS, 0)).unwrap();
    let without = draw(&strip, &seqs, 50);

    for missing in [1, usize::MAX] {
        strip.add(Segment::new(0..PIXELS, missing)).unwrap();
        assert_eq!(draw(&strip, &seqs, 50), without);
        assert!(!strip.finished(missing, &seqs, 1000));
        strip.remove(missing);
    }

    // It holds forever, also with nothing else on the strip.
    assert_eq!(draw(&strip, &[], 50), ([BLACK; PIXELS], Hold::Forever));
}

#[test]
fn a_frame_depends_on_nothing_that_was_drawn_or_changed_before() {
    const UNDER: usize = 0;
    const OVER: usize = 1;
    const SPARE: usize = 2;
    let seqs = playing([&BREATHE, &RED_THEN_BLUE, &STEADY_RED]);
    let background = Segment::new(0..PIXELS, UNDER).pixel_delay_ms(25);
    let overlay = Segment::new(2..7, OVER).pixel_delay_ms(-150);

    let mut direct: Strip<PIXELS> = Strip::new();
    direct.add(background).unwrap();
    direct.add(overlay).unwrap();
    direct.set_brightness(100);

    let mut roundabout: Strip<PIXELS> = Strip::new();
    let mut pixels = [[0; 3]; PIXELS];
    roundabout.set_brightness(7);
    roundabout.render(&mut pixels, &seqs, 5000);
    roundabout.add(background).unwrap();
    roundabout.render(&mut pixels, &seqs, 17);
    roundabout.add(Segment::new(0..PIXELS, SPARE)).unwrap();
    roundabout.render(&mut pixels, &seqs, 800);
    roundabout.remove(SPARE);
    roundabout.add(Segment::new(0..1, OVER)).unwrap();
    roundabout.remove(OVER);
    roundabout.add(overlay).unwrap();
    roundabout.set_brightness(100);
    roundabout.render(&mut pixels, &seqs, 123_456);

    // Out of order, and back to a time that was drawn already.
    for now in [640, 0, 70_000, 1999, 640] {
        let hold = roundabout.render(&mut pixels, &seqs, now);
        assert_eq!((pixels, hold), draw(&direct, &seqs, now), "at {now}");
    }
}

#[test]
fn one_strip_draws_the_same_into_pixels_with_white_and_without() {
    static WARM: SequenceBuf<2> = SequenceBuilder::new()
        .fade_to(Color::rgbw(65535, 20000, 0, 50000), 700, Transition::EaseIn)
        .fade_to(Color::rgbw(0, 300, 40000, 0), 300, Transition::EaseOut)
        .build_const();
    let seqs = playing([&WARM, &FLASH]);
    let mut strip: Strip<PIXELS> = Strip::new();
    strip
        .add(Segment::new(0..PIXELS, 0).spread_ms(1000))
        .unwrap();
    strip.add(Segment::new(2..4, 1)).unwrap();
    strip.set_brightness(200);

    let mut white_was_lit = false;
    for now in 0..1000 {
        let mut rgbw = [[0; 4]; PIXELS];
        let hold = strip.render(&mut rgbw, &seqs, now);
        let rgb = rgbw.map(|[r, g, b, _]| [r, g, b]);
        assert_eq!(draw(&strip, &seqs, now), (rgb, hold), "at {now}");
        white_was_lit |= rgbw.iter().any(|&[_, _, _, w]| w > 0);
    }
    assert!(white_was_lit);
}

// Finishing

#[test]
fn an_alert_ends_over_a_finished_wipe_without_blanking_it() {
    static WIPE: SequenceBuf<1> = SequenceBuilder::new()
        .fade_to(Color::GREEN, 200, Transition::Linear)
        .repeat(1)
        .build_const();
    static ALARM: SequenceBuf<2> = SequenceBuilder::new()
        .hold(Color::RED, 100)
        .hold(Color::BLACK, 100)
        .repeat(3)
        .build_const();
    const MAIN: usize = 0;
    const ALERT: usize = 1;

    let mut seqs = [Sequencer::new(), Sequencer::new()];
    seqs[MAIN].load(&WIPE);
    seqs[MAIN].play(0);
    let mut strip: Strip<PIXELS> = Strip::new();
    strip
        .add(Segment::new(0..PIXELS, MAIN).pixel_delay_ms(30))
        .unwrap();
    assert!(!strip.finished(MAIN, &seqs, 469));
    assert!(strip.finished(MAIN, &seqs, 470));

    seqs[ALERT].load(&ALARM);
    seqs[ALERT].play(1000);
    strip.add(Segment::new(0..PIXELS, ALERT)).unwrap();
    assert_eq!(draw(&strip, &seqs, 1000).0, [RED; PIXELS]);

    assert!(!strip.finished(ALERT, &seqs, 1599));
    assert!(strip.finished(ALERT, &seqs, 1600));
    strip.remove(ALERT);
    assert_eq!(draw(&strip, &seqs, 1600), ([GREEN; PIXELS], Hold::Forever));
}

#[test]
fn a_sequencer_finishes_with_the_last_of_its_segments() {
    let seqs = playing([&FLASH]);
    let in_step = Segment::new(0..5, 0);
    let staggered = Segment::new(5..10, 0).pixel_delay_ms(50);

    // In both orders, so the answer cannot come from the one that is asked first.
    for segments in [[in_step, staggered], [staggered, in_step]] {
        let mut strip: Strip<PIXELS> = Strip::new();
        for segment in segments {
            strip.add(segment).unwrap();
        }
        assert!(!strip.finished(0, &seqs, 100));
        assert!(!strip.finished(0, &seqs, 299));
        assert!(strip.finished(0, &seqs, 300));
    }
}

#[test]
fn a_sequencer_that_shows_nowhere_on_the_strip_has_not_finished_there() {
    let seqs = playing([&FLASH, &BREATHE]);
    let mut strip: Strip<PIXELS> = Strip::new();
    assert!(!strip.finished(0, &seqs, 1000));
    strip.add(Segment::new(0..PIXELS, 1)).unwrap();
    assert!(!strip.finished(0, &seqs, 1000));

    strip.add(Segment::new(0..PIXELS, 0)).unwrap();
    assert!(strip.finished(0, &seqs, 1000));
    strip.remove(0);
    assert!(!strip.finished(0, &seqs, 1000));
}

#[test]
fn a_loop_that_sleeps_on_the_hold_sees_a_segment_finish_that_runs_past_the_end() {
    // Six of its pixels are past the end and land later than anything on the strip. If they were
    // waited for, the hold would be forever while the segment had not finished.
    let seqs = playing([&FLASH]);
    let mut strip: Strip<PIXELS> = Strip::new();
    strip
        .add(Segment::new(6..16, 0).pixel_delay_ms(50))
        .unwrap();

    let mut now = 0;
    while !strip.finished(0, &seqs, now) {
        now += match draw(&strip, &seqs, now).1 {
            Hold::Changing => 1,
            Hold::For(ms) => ms.get().into(),
            Hold::Forever => panic!("the loop would sleep forever at {now}"),
        };
    }
    assert_eq!(now, 100 + 3 * 50);
}

#[test]
fn a_segment_with_no_pixel_on_the_strip_has_finished_as_soon_as_it_plays() {
    // It holds forever from the start, so a loop that sleeps on that would not ask again later.
    let seqs = playing([&FLASH]);
    for pixels in [4..4, PIXELS..PIXELS + 3, PIXELS + 1..PIXELS + 4] {
        let mut strip: Strip<PIXELS> = Strip::new();
        strip.add(Segment::new(pixels.clone(), 0)).unwrap();
        assert_eq!(draw(&strip, &seqs, 0).1, Hold::Forever, "{pixels:?}");
        assert!(strip.finished(0, &seqs, 0), "{pixels:?}");
    }
}

// Brightness, gamma and the bytes

/// The byte for a level of 0 to 255, worked out in floating point and not from the table.
fn gamma(level: u32) -> u8 {
    (255.0 * (f64::from(level) / 255.0).powf(2.5)).round() as u8
}

/// All four channels at one level.
fn gray(level: u16) -> Color {
    Color::rgbw(level, level, level, level)
}

#[test]
fn each_channel_goes_through_gamma_into_a_byte_of_its_own() {
    let color = Color::rgbw(65535, 0, 32768, 16384);
    assert_eq!(drawn(color, 255), [255, 0, gamma(128), gamma(64)]);
}

#[test]
fn gamma_is_exact_for_every_level() {
    for level in 0..=255 {
        // The lowest and the highest of the 256 values that are cut to this level.
        for channel in [level << 8, (level << 8) | 0xFF] {
            let expected = [gamma(level); 4];
            assert_eq!(drawn(gray(channel as u16), 255), expected, "{channel}");
        }
    }
}

#[test]
fn at_a_brightness_of_0_every_color_is_black() {
    for level in [0, 1, 255, 256, 32768, 65535] {
        assert_eq!(drawn(gray(level), 0), [0; 4], "{level}");
    }
}

#[test]
fn brightness_comes_before_gamma() {
    for brightness in 0..=255 {
        let expected = [gamma(brightness.into()); 4];
        assert_eq!(drawn(gray(65535), brightness), expected, "{brightness}");
    }
    // Applied after gamma, half the brightness would be half the light.
    assert_eq!(drawn(gray(65535), 128), [46; 4]);
}

/// Every level but 0, on a segment of 65535 pixels.
fn every_level(_playhead_ms: i32, index: u16, _count: u16) -> Sample {
    Sample {
        color: gray(index + 1),
        hold: Hold::Forever,
    }
}

/// The level is `channel * brightness / 255` cut to 8 bits, or one more, because the crate
/// divides by 256 after adding 1 to the brightness.
#[test]
fn brightness_is_a_division_by_255_or_one_level_above_it_and_never_steps_backwards() {
    let mut strip: Strip<65535, 1> = Strip::new();
    strip
        .add(Segment::new(0..65535, 0).color_fn(every_level))
        .unwrap();
    let gamma: [u8; 256] = array::from_fn(|level| gamma(level as u32));

    let mut pixels = Box::new([[0; 3]; 65535]);
    let mut dimmer = pixels.clone();
    for brightness in 0..=255 {
        strip.set_brightness(brightness);
        strip.render(&mut pixels, &[Sequencer::new()], 0);

        let mut previous = 0;
        for (i, (&[byte, ..], &[dimmer, ..])) in pixels.iter().zip(dimmer.iter()).enumerate() {
            let channel = i + 1;
            let level = channel * usize::from(brightness) / 255 / 256;
            let near = byte == gamma[level] || byte == gamma[(level + 1).min(255)];
            assert!(near, "{channel} at a brightness of {brightness}");
            assert!(byte >= previous, "{channel} is dimmer than the level below");
            assert!(byte >= dimmer, "{brightness} is dimmer than the one below");
            previous = byte;
        }
        dimmer.clone_from(&pixels);
    }
}
