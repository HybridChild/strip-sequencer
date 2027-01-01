//! The tests of the README and the guide. `../docs.rs` makes a crate of this file and the code in
//! `README.md` and `docs/FEATURES.md`.
//!
//! The `readme!` line stands for the program in the README.
//!
//! The items of the guide are in scope here, also its `use strip_sequencer::*`. A `guide!` line
//! stands for the statements of the block under that heading, or of a later one if a number
//! follows, so the lines after it can use the variables of the block.
//!
//! Each recipe is checked twice. A property of its frames says what broke, and a hash shows that
//! something did, down to the last bit.

// The guide shows more than it uses.
#![allow(unused)]

use smart_leds_trait::{RGB8, RGBW, SmartLedsWrite, White};
use std::array;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::panic;
use std::sync::Mutex;

/// When every recipe starts. It is a second before 2^32 ms, so if the time were cut to 32 bits
/// anywhere on its way to the playhead, the animation would jump in the middle of a test.
const START: u64 = (1 << 32) - 1000;

const BLACK: [u8; 3] = [0, 0, 0];
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];

// What the guide leaves to the reader

fn millis() -> u64 {
    START
}

fn write_to_strip(_pixels: &[[u8; 3]; PIXELS]) {}
fn send_bytes(_bytes: &[u8]) {}
fn sleep_ms(_ms: u32) {}
fn sleep_ms_or_event(_ms: u32) {}
fn wait_for_event() {}

fn show_error(error: SequenceError) {
    panic!("{error}");
}

struct Driver<C>(PhantomData<C>);

impl<C> SmartLedsWrite for Driver<C> {
    type Error = ();
    type Color = C;

    fn write<T, I>(&mut self, _pixels: T) -> Result<(), ()>
    where
        T: IntoIterator<Item = I>,
        I: Into<C>,
    {
        Ok(())
    }
}

enum Event {
    Alert,
}

struct Events;

impl Events {
    async fn receive(&self) -> Event {
        Event::Alert
    }
}

struct Instant;

impl Instant {
    fn now() -> Self {
        Self
    }

    fn as_millis(&self) -> u64 {
        START
    }
}

struct Duration;

impl Duration {
    fn from_millis(_ms: u64) -> Self {
        Self
    }
}

async fn with_timeout<F: Future>(_timeout: Duration, future: F) -> Result<F::Output, ()> {
    Ok(future.await)
}

// The README

/// The program in the README, on a clock that moves only while it sleeps.
mod readme {
    use super::*;

    thread_local! {
        static NOW: Cell<u64> = const { Cell::new(START) };
        /// The color of the first pixel in each frame, and when it was sent.
        static FRAMES: RefCell<Vec<(u64, [u8; 3])>> = const { RefCell::new(Vec::new()) };
    }

    fn millis() -> u64 {
        NOW.get()
    }

    fn sleep_ms(ms: u32) {
        NOW.set(NOW.get() + u64::from(ms));
    }

    fn wait_for_event() {
        panic!("a blink always has a next change");
    }

    /// Ends the program after a few frames, because it never returns.
    fn write_to_strip(pixels: &[[u8; 3]; PIXELS]) {
        assert_eq!(*pixels, [pixels[0]; PIXELS]);
        FRAMES.with_borrow_mut(|frames| frames.push((millis() - START, pixels[0])));
        if FRAMES.with_borrow(Vec::len) == 5 {
            panic::resume_unwind(Box::new(()));
        }
    }

    readme!();

    #[test]
    fn the_program_draws_a_frame_every_500_ms_by_turns_red_and_black() {
        // If it ended for any other reason, there are too few frames.
        let _ = panic::catch_unwind(|| main());
        assert_eq!(
            FRAMES.take(),
            [
                (0, RED),
                (500, BLACK),
                (1000, RED),
                (1500, BLACK),
                (2000, RED)
            ]
        );
    }
}

// What the guide says

/// The type that the guide shows is the one in the crate.
const _: fn(ColorFn) -> strip_sequencer::ColorFn = |color_fn| color_fn;

/// Everything together can be a `static` behind a lock.
static LEDS: Mutex<Leds> = Mutex::new(Leds::new());

/// The rows of the table in the guide whose first line begins with `heading`.
fn rows(heading: &str) -> impl Iterator<Item = &'static str> {
    GUIDE
        .lines()
        .skip_while(move |line| !line.trim_start().starts_with(heading))
        .skip(1)
        .take_while(|line| !line.is_empty() && *line != "```")
}

fn numbers(text: &str) -> Vec<u64> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter_map(|number| number.parse().ok())
        .collect()
}

#[test]
fn the_playhead_goes_through_the_six_calls_as_the_table_says() {
    let mut seq = Sequencer::new();
    let mut calls = 0;
    for row in rows("clock   call") {
        let columns: Vec<_> = row
            .split("  ")
            .map(str::trim)
            .filter(|column| !column.is_empty())
            .collect();
        let [clock, call, playhead] = columns[..] else {
            panic!("not three columns: {row}");
        };
        let clock: u64 = clock.parse().unwrap();
        match call.trim_end_matches(')').split_once('(') {
            Some(("load", _)) => seq.load(&TRAFFIC),
            Some(("play", now)) => seq.play(now.parse().unwrap()),
            Some(("pause", now)) => seq.pause(now.parse().unwrap()),
            Some(("seek", playhead_ms)) => seq.seek(playhead_ms.parse().unwrap()),
            _ => panic!("not a call: {row}"),
        }
        match numbers(playhead)[..] {
            [stands_at] => {
                assert_eq!(seq.playhead(clock), stands_at as i32, "{row}");
                assert_eq!(seq.playhead(clock + 1000), stands_at as i32, "{row}");
            }
            [is_at, now] => assert_eq!(seq.playhead(now), is_at as i32, "{row}"),
            _ => panic!("not a playhead: {row}"),
        }
        calls += 1;
    }
    assert_eq!(calls, 6);
}

#[test]
fn the_four_calls_leave_the_playhead_standing_where_the_last_one_put_it() {
    guide!("Setup");
    guide!("Playing a sequence");
    assert!(!seqs[MAIN].is_playing());
    assert_eq!(seqs[MAIN].playhead(START), 250);
}

#[test]
fn a_32_bit_tick_is_extended_across_its_wrap() {
    let mut clock = Clock64 { last: 0, total: 0 };
    let before_the_wrap = u32::MAX - 99;
    assert_eq!(clock.extend(before_the_wrap), before_the_wrap.into());
    assert_eq!(clock.extend(u32::MAX), u32::MAX.into());
    assert_eq!(clock.extend(0), 1 << 32);
    assert_eq!(clock.extend(4000), (1 << 32) + 4000);
}

#[test]
fn recoloring_a_sequence_built_at_run_time_does_not_start_it_over() {
    guide!("Setup");
    guide!("Sequences built at run time");
    let at_the_top = START + 800;
    let green = Color::hsv(0x5555, 255, 255);
    assert_eq!(seqs[USER].sample(at_the_top).color, green);

    let now = START + 500;
    recolor(&mut seqs[USER], pulse(Color::RED, 800).unwrap(), now);
    assert_eq!(seqs[USER].playhead(now), 500);
    assert_eq!(seqs[USER].sample(at_the_top).color, Color::RED);
}

#[test]
fn a_channel_goes_dark_below_the_brightness_in_the_table() {
    let mut channels = 0;
    for row in rows("| Channel, of 255").skip(1) {
        let [channel, first_lit] = numbers(row)[..] else {
            panic!("not two numbers: {row}");
        };
        let color = Color::rgb8(channel as u8, 0, 0);
        let mut seqs = [Sequencer::<SequenceBuf<1>>::with_storage()];
        seqs[0].load_owned(SequenceBuilder::new().hold(color, 1).build().unwrap());
        let mut strip: Strip<1> = Strip::new();
        strip.add(Segment::new(0..1, 0)).unwrap();

        let mut pixels = [WHITE];
        strip.set_brightness(first_lit as u8 - 1);
        strip.render(&mut pixels, &seqs, START);
        assert_eq!(pixels, [BLACK], "{row}");
        strip.set_brightness(first_lit as u8);
        strip.render(&mut pixels, &seqs, START);
        assert_ne!(pixels, [BLACK], "{row}");
        channels += 1;
    }
    assert_eq!(channels, 3);
}

#[test]
fn sparkle_keeps_its_hold_and_lights_about_an_eighth_of_the_pixels() {
    guide!("Setup");
    guide!("Drawing with a function");

    let mut lit = 0;
    for slot in 0..200 {
        let now = START + slot * 128;
        let hold = strip.render(&mut pixels, &seqs, now);
        assert_eq!(hold, Hold::for_ms(128));
        lit += pixels.iter().filter(|&&pixel| pixel == WHITE).count();

        let first = pixels;
        let hold = strip.render(&mut pixels, &seqs, now + 127);
        assert_eq!((pixels, hold), (first, Hold::for_ms(1)));
    }
    // An eighth of 30 pixels in 200 slots is 750.
    assert!((600..900).contains(&lit), "{lit}");
}

// The recipes

/// What a segment shows on a strip of its own.
fn alone(segment: Segment, seqs: &[Sequencer], now: u64) -> ([[u8; 3]; PIXELS], Hold) {
    let mut strip: Strip<PIXELS> = Strip::new();
    strip.add(segment).unwrap();
    let mut pixels = [[0; 3]; PIXELS];
    let hold = strip.render(&mut pixels, seqs, now);
    (pixels, hold)
}

/// Whether no channel of `a` is brighter than that of `b`.
fn no_brighter(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(&a, b)| a <= b)
}

#[test]
fn a_solid_color_is_never_drawn_twice_unless_someone_plays_it() {
    guide!("Setup");
    guide!("Solid color");
    let hold = strip.render(&mut pixels, &seqs, START);
    assert_eq!((pixels, hold), ([BLUE; PIXELS], Hold::Forever));

    seqs[MAIN].play(START);
    for now in [START, START + 1000] {
        let hold = strip.render(&mut pixels, &seqs, now);
        assert_eq!((pixels, hold), ([BLUE; PIXELS], Hold::for_ms(1000)));
    }
}

#[test]
fn a_new_color_fades_in_from_the_one_that_shows() {
    guide!("Setup");
    guide!("Fading to a new color");

    // The first starts from black, because nothing was loaded.
    strip.render(&mut pixels, &seqs, START);
    assert_eq!(pixels, [BLACK; PIXELS]);

    // The second starts from the middle of the first.
    strip.render(&mut pixels, &seqs, START + 150);
    let between = pixels;
    assert!(matches!(between[0], [0, 1..=254, 0]), "{:?}", between[0]);
    show_status(&mut seqs[MAIN], Color::RED, START + 150);
    strip.render(&mut pixels, &seqs, START + 150);
    assert_eq!(pixels, between);

    let hold = strip.render(&mut pixels, &seqs, START + 449);
    assert_eq!(hold, Hold::Changing);
    let hold = strip.render(&mut pixels, &seqs, START + 450);
    assert_eq!((pixels, hold), ([RED; PIXELS], Hold::Forever));
}

#[test]
fn a_new_color_that_is_not_interrupted_lands_after_300_ms() {
    guide!("Setup");
    guide!("Fading to a new color");
    let hold = strip.render(&mut pixels, &seqs, START + 299);
    assert_eq!(hold, Hold::Changing);
    let hold = strip.render(&mut pixels, &seqs, START + 300);
    assert_eq!((pixels, hold), ([GREEN; PIXELS], Hold::Forever));
}

#[test]
fn blink_turns_the_whole_strip_red_and_black_every_500_ms() {
    guide!("Setup");
    guide!("Blink");
    for half in 0..8 {
        let color = if half % 2 == 0 { RED } else { BLACK };
        for (offset, left) in [(0, 500), (250, 250), (499, 1)] {
            let now = START + half * 500 + offset;
            let hold = strip.render(&mut pixels, &seqs, now);
            assert_eq!((pixels, hold), ([color; PIXELS], Hold::for_ms(left)));
        }
    }
}

#[test]
fn breathe_rises_to_white_at_1000_ms_and_falls_to_black_at_2000() {
    guide!("Setup");
    guide!("Breathe");
    strip.render(&mut pixels, &seqs, START);
    assert_eq!(pixels, [BLACK; PIXELS]);

    for t in 1..=2000 {
        let previous = pixels[0];
        let hold = strip.render(&mut pixels, &seqs, START + t);
        assert_eq!(pixels, [pixels[0]; PIXELS]);
        assert_eq!(hold, Hold::Changing);
        // Never compare the rise with the fall. The progress of a fade is rounded down, so the
        // two do not mirror each other exactly.
        if t <= 1000 {
            assert!(no_brighter(previous, pixels[0]), "it falls at {t}");
        } else {
            assert!(no_brighter(pixels[0], previous), "it rises at {t}");
        }
        match t {
            1000 => assert_eq!(pixels[0], WHITE),
            2000 => assert_eq!(pixels[0], BLACK),
            _ => {}
        }
    }
}

#[test]
fn a_comet_gets_no_brighter_from_its_head_back() {
    guide!("Setup");
    guide!("Comet");
    for t in (0..3000).step_by(7) {
        strip.render(&mut pixels, &seqs, START + t);

        // The head is the pixel that is earliest in the loop of 500 ms. From there back along the
        // strip, and on from its far end, every pixel is later in the loop than the one before.
        // The walk does not meet the next head, because the 29 pixels span only 464 ms.
        let place = |i: usize| (t as i32 - 16 * i as i32).rem_euclid(500);
        let head = (0..PIXELS).min_by_key(|&i| place(i)).unwrap();
        assert_eq!(pixels[head], WHITE, "pixel {head} at {t}");
        for back in 1..PIXELS {
            let here = (head + PIXELS - back) % PIXELS;
            let ahead = (here + 1) % PIXELS;
            assert!(
                no_brighter(pixels[here], pixels[ahead]),
                "pixel {here} at {t}"
            );
        }
    }
}

#[test]
fn a_rainbow_moves_one_pixel_every_100_ms_and_has_no_seam() {
    guide!("Setup");
    guide!("Rainbow");
    for t in (0..6000).step_by(13) {
        strip.render(&mut pixels, &seqs, START + t);
        let mut moved = pixels;
        moved.rotate_right(1);
        strip.render(&mut pixels, &seqs, START + t + 100);
        assert_eq!(pixels, moved, "at {t}");
    }
}

#[test]
fn a_static_gradient_is_the_same_a_month_later() {
    guide!("Setup");
    guide!("Static gradient");
    let hold = strip.render(&mut pixels, &seqs, START);
    assert_eq!(hold, Hold::Forever);
    let first = pixels;

    let a_month_later = START + 30 * 24 * 3600 * 1000;
    let hold = strip.render(&mut pixels, &seqs, a_month_later);
    assert_eq!((pixels, hold), (first, Hold::Forever));
}

#[test]
fn a_wipe_takes_1070_ms_and_stays_until_its_segment_is_removed() {
    guide!("Setup");
    guide!("Wipe");
    for t in [0, 199, 1000, 1069] {
        assert!(!strip.finished(MAIN, &seqs, START + t), "at {t}");
    }
    assert!(strip.finished(MAIN, &seqs, START + 1070));

    for t in [1070, 61_070] {
        let hold = strip.render(&mut pixels, &seqs, START + t);
        assert_eq!((pixels, hold), ([GREEN; PIXELS], Hold::Forever));
    }

    strip.remove(MAIN);
    strip.render(&mut pixels, &seqs, START + 61_070);
    assert_eq!(pixels, [BLACK; PIXELS]);
}

#[test]
fn a_progress_bar_ends_between_two_pixels_or_in_a_partly_lit_one() {
    guide!("Setup");
    guide!("Progress bar");
    let mut show = |percent| {
        set_progress(&mut seqs[MAIN], percent);
        let hold = strip.render(&mut pixels, &seqs, START);
        assert_eq!(hold, Hold::Forever);
        pixels
    };
    assert_eq!(show(0), [BLACK; PIXELS]);
    assert_eq!(show(100), [RED; PIXELS]);

    let half = show(50);
    assert_eq!(half[..15], [RED; 15]);
    assert_eq!(half[15..], [BLACK; 15]);

    // A quarter of the strip is 7.5 pixels.
    let quarter = show(25);
    assert_eq!(quarter[..7], [RED; 7]);
    assert!(matches!(quarter[7], [1..=254, 0, 0]), "{:?}", quarter[7]);
    assert_eq!(quarter[8..], [BLACK; 22]);
}

#[test]
fn a_meter_runs_from_green_to_red_and_is_lit_as_far_as_the_bar() {
    guide!("Setup");
    guide!("Meter");
    let mut show = |percent| {
        set_progress(&mut seqs[MAIN], percent);
        let hold = strip.render(&mut pixels, &seqs, START);
        assert_eq!(hold, Hold::Forever);
        pixels
    };
    let full = show(100);
    assert_eq!(full[0], GREEN);
    assert_eq!(full[PIXELS - 1], RED);

    let quarter = show(25);
    assert_eq!(quarter[..7], full[..7]);
    assert!(no_brighter(quarter[7], full[7]));
    assert_ne!(quarter[7], full[7]);
    assert_ne!(quarter[7], BLACK);
    assert_eq!(quarter[8..], [BLACK; 22]);
}

#[test]
fn twinkle_gives_every_pixel_a_moment_of_its_own() {
    guide!("Setup");
    guide!("Twinkle");

    // White at one moment of the loop, so the loop is 1980 ms.
    assert_eq!(TWINKLE.at(80).color, Color::RGB_WHITE);
    assert_eq!(TWINKLE.at(80 + 1980).color, Color::RGB_WHITE);

    let lags: [u64; PIXELS] = array::from_fn(|i| u64::from(hash(i as u32) % 1980));
    let mut distinct = lags.to_vec();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), PIXELS);

    // That is not enough. If neighbors were only a few different times apart, the strip would
    // flash one pixel after the other.
    let mut steps: Vec<_> = lags
        .windows(2)
        .map(|pair| (pair[1] + 1980 - pair[0]) % 1980)
        .collect();
    steps.sort();
    steps.dedup();
    assert!(steps.len() >= 25, "{steps:?}");

    // The first pixel does not lag, so each of the others shows what that one showed before.
    assert_eq!(lags[0], 0);
    for t in (2000..6000).step_by(97) {
        strip.render(&mut pixels, &seqs, START + t);
        let frame = pixels;
        for (i, lag) in lags.into_iter().enumerate() {
            strip.render(&mut pixels, &seqs, START + t - lag);
            assert_eq!(frame[i], pixels[0], "pixel {i} at {t}");
        }
    }
}

#[test]
fn two_animations_side_by_side_each_show_what_they_show_alone() {
    guide!("Setup");
    guide!("Two animations side by side");
    for t in (0..3000).step_by(11) {
        let now = START + t;
        let hold = strip.render(&mut pixels, &seqs, now);
        let (left, left_hold) = alone(Segment::new(0..15, MAIN), &seqs, now);
        let (right, right_hold) = alone(Segment::new(15..30, OTHER), &seqs, now);
        assert_eq!(pixels[..15], left[..15], "at {t}");
        assert_eq!(pixels[15..], right[15..], "at {t}");
        assert_eq!(hold, left_hold.min(right_hold), "at {t}");
    }
}

#[test]
fn two_halves_mirror_each_other_and_move_to_the_center_one_pixel_every_20_ms() {
    guide!("Setup");
    guide!("Two halves converging");
    for t in (0..3000).step_by(13) {
        strip.render(&mut pixels, &seqs, START + t);
        let before = pixels;
        strip.render(&mut pixels, &seqs, START + t + 20);
        assert_eq!(pixels[1..15], before[..14], "at {t}");
        assert!(pixels.iter().eq(pixels.iter().rev()), "at {t}");
    }
}

/// What the recipe does in the frame loop, before `render()`.
fn remove_finished_alert(strip: &mut Strip<PIXELS>, seqs: &[Sequencer], now: u64) {
    guide!("Alert over a background", 2);
}

/// What the background of the alert shows by itself.
fn background(seqs: &[Sequencer], now: u64) -> [[u8; 3]; PIXELS] {
    alone(Segment::new(0..PIXELS, BACKGROUND), seqs, now).0
}

#[test]
fn an_alert_covers_the_background_which_is_then_where_it_would_have_been() {
    guide!("Setup");
    guide!("Alert over a background");
    let raised = START + 400;
    raise_alert(&mut seqs, &mut strip, raised);
    strip.render(&mut pixels, &seqs, raised + 60);
    assert_eq!(pixels, [RED; PIXELS]);

    // It ends on 120 ms of black, which covers the background to the last.
    let now = raised + 719;
    remove_finished_alert(&mut strip, &seqs, now);
    strip.render(&mut pixels, &seqs, now);
    assert_eq!(pixels, [BLACK; PIXELS]);
    assert_ne!(background(&seqs, now), [BLACK; PIXELS]);

    remove_finished_alert(&mut strip, &seqs, raised + 720);
    for t in (720..6600).step_by(41) {
        strip.render(&mut pixels, &seqs, raised + t);
        assert_eq!(pixels, background(&seqs, raised + t), "{t} after it");
    }
}

#[test]
fn an_alert_that_is_canceled_uncovers_the_background_early() {
    guide!("Setup");
    guide!("Alert over a background");
    raise_alert(&mut seqs, &mut strip, START + 400);
    strip.remove(ALERT);
    strip.render(&mut pixels, &seqs, START + 460);
    assert_eq!(pixels, background(&seqs, START + 460));
}

#[test]
fn an_alert_that_is_raised_again_starts_over_and_takes_no_more_room() {
    guide!("Setup");
    guide!("Alert over a background");
    raise_alert(&mut seqs, &mut strip, START + 400);
    let raised_again = START + 700;
    raise_alert(&mut seqs, &mut strip, raised_again);

    // The first would have ended long before.
    let now = raised_again + 719;
    remove_finished_alert(&mut strip, &seqs, now);
    strip.render(&mut pixels, &seqs, now);
    assert_eq!(pixels, [BLACK; PIXELS]);

    // With one alert over the background there is room for two more segments.
    for _ in 0..2 {
        assert_eq!(strip.add(Segment::new(0..0, ALERT)), Ok(()));
    }
    assert_eq!(strip.add(Segment::new(0..0, ALERT)), Err(StripFull));

    let now = raised_again + 720;
    remove_finished_alert(&mut strip, &seqs, now);
    strip.render(&mut pixels, &seqs, now);
    assert_eq!(pixels, background(&seqs, now));
}

// The frames of StripSequencer
//
// Every recipe against the hashes in StripSequencer's `tests/docs.cpp`: the first of its build
// without white, in pixels of three bytes, and the second of its build with white, in pixels of
// four.
//
// Never replace a hash with the one that a failure shows. If the frames are right, they have to
// change in StripSequencer too, and the new hash comes from there.

/// How long after the start each frame is drawn. They cross 2^32 ms at 1000, and are at and
/// around the times when a recipe changes. The last is a day later, for what holds forever.
const TIMES: [u64; 28] = [
    0, 1, 16, 49, 50, 99, 100, 250, 499, 500, 501, 719, 720, 999, 1000, 1001, 1069, 1070, 1219,
    1220, 1500, 1980, 2000, 2999, 3000, 4500, 6000, 86_400_000,
];

/// FNV-1a over the bytes of every frame and its hold.
struct Hash(u32);

impl Hash {
    fn add<const C: usize>(&mut self, pixels: &[[u8; C]], hold: Hold) {
        let hold = match hold {
            Hold::Changing => 0,
            Hold::For(ms) => ms.get(),
            Hold::Forever => u32::MAX,
        };
        for &byte in pixels.as_flattened().iter().chain(&hold.to_le_bytes()) {
            self.0 = (self.0 ^ u32::from(byte)).wrapping_mul(16_777_619);
        }
    }
}

/// Draws a recipe at all the times. `before_frame` is called before each, with the time since
/// the start.
fn assert_hashes<S: AsRef<Sequence>, const N: usize>(
    mut strip: Strip<PIXELS>,
    mut seqs: [Sequencer<S>; N],
    mut before_frame: impl FnMut(&mut Strip<PIXELS>, &mut [Sequencer<S>; N], u64),
    expected: [u32; 2],
) {
    let (mut rgb, mut rgbw) = (Hash(2_166_136_261), Hash(2_166_136_261));
    for t in TIMES {
        before_frame(&mut strip, &mut seqs, t);
        let mut pixels = [[0; 3]; PIXELS];
        let hold = strip.render(&mut pixels, &seqs, START + t);
        rgb.add(&pixels, hold);
        let mut pixels = [[0; 4]; PIXELS];
        let hold = strip.render(&mut pixels, &seqs, START + t);
        rgbw.add(&pixels, hold);
    }
    let hashes = [rgb.0, rgbw.0];
    assert!(hashes == expected, "{hashes:08X?} is not {expected:08X?}");
}

/// Moves a bar to another value for each frame, because the time does not move it. Some of
/// them end inside a pixel, and some between two.
fn move_bar() -> impl FnMut(&mut Strip<PIXELS>, &mut [Sequencer; 2], u64) {
    let mut percents = [0, 1, 3, 25, 33, 50, 67, 99, 100].into_iter().cycle();
    move |_, seqs, _| set_progress(&mut seqs[MAIN], percents.next().unwrap())
}

#[test]
fn solid_color_matches_its_hashes() {
    guide!("Setup");
    guide!("Solid color");
    assert_hashes(strip, seqs, |_, _, _| {}, [0x5DA56C8D, 0x179CAED5]);
}

#[test]
fn fading_to_a_new_color_matches_its_hashes() {
    guide!("Setup");
    guide!("Fading to a new color");
    // StripSequencer recorded these with the solid color still loaded, so the first fade starts
    // from blue.
    seqs[MAIN].load(&READY);
    show_status(&mut seqs[MAIN], Color::GREEN, START);
    let red_at_100 = |_: &mut _, seqs: &mut [_; 1], t| {
        if t == 100 {
            show_status(&mut seqs[MAIN], Color::RED, START + t);
        }
    };
    assert_hashes(strip, seqs, red_at_100, [0x0032418F, 0x76B96979]);
}

#[test]
fn blink_matches_its_hashes() {
    guide!("Setup");
    guide!("Blink");
    assert_hashes(strip, seqs, |_, _, _| {}, [0x2E7AF85D, 0x6B34857F]);
}

#[test]
fn breathe_matches_its_hashes() {
    guide!("Setup");
    guide!("Breathe");
    assert_hashes(strip, seqs, |_, _, _| {}, [0x6D65D87F, 0x708BDB15]);
}

#[test]
fn comet_matches_its_hashes() {
    guide!("Setup");
    guide!("Comet");
    assert_hashes(strip, seqs, |_, _, _| {}, [0x47EB87BC, 0xAE9C2180]);
}

#[test]
fn rainbow_matches_its_hashes() {
    guide!("Setup");
    guide!("Rainbow");
    assert_hashes(strip, seqs, |_, _, _| {}, [0x1B564ABF, 0x453F37AF]);
}

#[test]
fn static_gradient_matches_its_hashes() {
    guide!("Setup");
    guide!("Static gradient");
    assert_hashes(strip, seqs, |_, _, _| {}, [0x16368FF5, 0xDC6FC5A5]);
}

#[test]
fn wipe_matches_its_hashes() {
    guide!("Setup");
    guide!("Wipe");
    assert_hashes(strip, seqs, |_, _, _| {}, [0x36B89F90, 0xE4FFEE26]);
}

#[test]
fn progress_bar_matches_its_hashes() {
    guide!("Setup");
    guide!("Progress bar");
    assert_hashes(strip, seqs, move_bar(), [0x485069EC, 0x9F3FF124]);
}

#[test]
fn meter_matches_its_hashes() {
    guide!("Setup");
    guide!("Meter");
    assert_hashes(strip, seqs, move_bar(), [0xC085F950, 0x558B90C0]);
}

#[test]
fn twinkle_matches_its_hashes() {
    guide!("Setup");
    guide!("Twinkle");
    assert_hashes(strip, seqs, |_, _, _| {}, [0x49A0F6BF, 0x9BFC22C7]);
}

#[test]
fn two_animations_side_by_side_matches_its_hashes() {
    guide!("Setup");
    guide!("Two animations side by side");
    assert_hashes(strip, seqs, |_, _, _| {}, [0x2BE780C7, 0xEFD09AE5]);
}

#[test]
fn two_halves_converging_matches_its_hashes() {
    guide!("Setup");
    guide!("Two halves converging");
    assert_hashes(strip, seqs, |_, _, _| {}, [0xCE36F069, 0x0EDAA2A5]);
}

#[test]
fn alert_over_a_background_matches_its_hashes() {
    guide!("Setup");
    guide!("Alert over a background");
    let raise_at_500 = |strip: &mut _, seqs: &mut [_; 2], t| {
        if t == 500 {
            raise_alert(seqs, strip, START + t);
        }
        remove_finished_alert(strip, seqs, START + t);
    };
    assert_hashes(strip, seqs, raise_at_500, [0xF6536567, 0xF2C98435]);
}
