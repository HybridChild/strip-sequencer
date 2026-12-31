mod common;

use common::drawn;
use std::cell::RefCell;
use strip_sequencer::{
    Color, Hold, Sample, Segment, Sequence, SequenceBuf, SequenceBuilder, Sequencer, Strip,
    Transition, hash,
};

const PIXELS: usize = 10;

/// The place of the one sequencer that most tests have.
const SEQ: usize = 0;

const MS_PER_DAY: u64 = 24 * 60 * 60 * 1000;

/// The furthest a pixel can lag, in milliseconds. In 1/256 ms, that has to fit an `i32`.
const LARGEST_LAG: i64 = (1 << 23) - 1;

static WIPE: SequenceBuf<1> = SequenceBuilder::new()
    .start_color(Color::BLACK)
    .fade_to(Color::GREEN, 200, Transition::Linear)
    .landing_color(Color::GREEN)
    .repeat(1)
    .build_const();

/// A loop of 777 ms, which divides neither a power of two nor a day.
static ENDLESS: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RED, 400)
    .fade_to(Color::GREEN, 377, Transition::Linear)
    .build_const();

/// Different before its start, in the middle and after its end, so a pixel shows which of them
/// it is at.
static THREE_COLORS: SequenceBuf<1> = SequenceBuilder::new()
    .start_color(Color::BLUE)
    .fade_to(Color::RED, 1000, Transition::Linear)
    .landing_color(Color::GREEN)
    .repeat(1)
    .build_const();

/// Always in the middle of a fade.
static BREATHE: SequenceBuf<2> = SequenceBuilder::new()
    .fade_to(Color::RGB_WHITE, 1000, Transition::Linear)
    .fade_to(Color::BLACK, 1000, Transition::Linear)
    .build_const();

/// A sequencer that has loaded `sequence`, and stands at 0.
fn loaded(sequence: &'static Sequence) -> Sequencer {
    let mut seq = Sequencer::new();
    seq.load(sequence);
    seq
}

/// A strip with one segment.
fn strip_with<const N: usize>(segment: Segment) -> Strip<N> {
    let mut strip = Strip::new();
    strip.add(segment).unwrap();
    strip
}

/// Draws one segment alone.
fn draw(segment: Segment, seq: &Sequencer, now: u64) -> ([[u8; 4]; PIXELS], Hold) {
    let mut pixels = [[0; 4]; PIXELS];
    let hold = strip_with(segment).render(&mut pixels, std::slice::from_ref(seq), now);
    (pixels, hold)
}

/// Whether one segment alone has finished.
fn finished(segment: Segment, seq: &Sequencer, now: u64) -> bool {
    strip_with::<PIXELS>(segment).finished(SEQ, std::slice::from_ref(seq), now)
}

fn always_changing(_playhead_ms: i32, _index: u16, _count: u16) -> Sample {
    Sample {
        color: Color::RED,
        hold: Hold::Changing,
    }
}

fn never_changing(_playhead_ms: i32, _index: u16, _count: u16) -> Sample {
    Sample {
        color: Color::RED,
        hold: Hold::Forever,
    }
}

/// What a `ColorFn` was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Call {
    playhead_ms: i32,
    index: u16,
    count: u16,
}

thread_local! {
    /// The calls to `recording()`, in order. Every test runs on a thread of its own.
    static CALLS: RefCell<Vec<Call>> = const { RefCell::new(Vec::new()) };
}

/// Green, and every call is kept in `CALLS`.
fn recording(playhead_ms: i32, index: u16, count: u16) -> Sample {
    CALLS.with_borrow_mut(|calls| {
        calls.push(Call {
            playhead_ms,
            index,
            count,
        });
    });
    Sample {
        color: Color::GREEN,
        hold: Hold::Changing,
    }
}

/// Where each pixel of a segment looks while the playhead is at 0, on a strip of `N` pixels.
fn playheads<const N: usize>(segment: Segment) -> Vec<i32> {
    let strip = strip_with::<N>(segment.color_fn(recording));
    strip.render(&mut [[0; 4]; N], &[Sequencer::new()], 0);
    CALLS
        .take()
        .into_iter()
        .map(|call| call.playhead_ms)
        .collect()
}

/// What `sequence` shows at a position that need not fit an `i32`, for a sequence that is either
/// finite or has a loop of `loop_ms`.
fn shown_at(sequence: &Sequence, loop_ms: Option<i128>, position: i128) -> Color {
    let playhead = match loop_ms {
        Some(loop_ms) => position.rem_euclid(loop_ms),
        None => position.clamp(i32::MIN.into(), i32::MAX.into()),
    };
    sequence.at(playhead as i32).color
}

// The pixel delay

#[test]
fn a_spread_puts_every_pixel_where_an_even_division_would_on_a_ring_of_up_to_511() {
    // Pixel i belongs i * total / count behind the first. Keeping the delay to 1/256 ms moves it
    // by less than 1 ms on a ring this short, and cutting the lag to whole milliseconds by less
    // than 1 more. With a delay in whole milliseconds, a spread of 1000 ms over 30 pixels would
    // be 10 ms out at the last one, which shows as a seam.
    for total in [1, 7, 1000, 1980, 3000, 65_535, 999_999, 8_388_607] {
        for count in 1..=511 {
            let looks_at = playheads::<511>(Segment::new(0..count, SEQ).spread_ms(total));
            assert_eq!(looks_at.len(), count);

            for (i, playhead) in (0..).zip(looks_at) {
                // Everything times the count, so nothing here rounds.
                let count = count as i64;
                let error = -i64::from(playhead) * count - i * i64::from(total);
                assert!(
                    -2 * count < error && error < count,
                    "pixel {i} of {count} looks at {playhead}, with {total} ms spread"
                );
            }
        }
    }
}

#[test]
fn the_last_delay_counts_and_a_spread_is_the_delay_times_the_number_of_pixels() {
    for ms in [0, 1, 30, -30, 777, -1000] {
        let expected: Vec<i32> = (0..10)
            .map(|i| if ms < 0 { (9 - i) * ms } else { -i * ms })
            .collect();

        let segment = Segment::new(0..PIXELS, SEQ);
        let spread = segment.pixel_delay_ms(5).spread_ms(10 * ms);
        assert_eq!(playheads::<PIXELS>(spread), expected, "{ms} ms, spread");
        let delay = segment.spread_ms(5).pixel_delay_ms(ms);
        assert_eq!(playheads::<PIXELS>(delay), expected, "{ms} ms per pixel");
    }
}

#[test]
fn a_delay_that_is_too_long_is_clamped_for_a_segment_of_any_length() {
    // With a negative delay pixel 0 lags the most, so a strip of one pixel shows the largest lag
    // of a segment of any length.
    let largest_lag = |segment| -i64::from(playheads::<1>(segment)[0]);

    for count in 2..=65535_i64 {
        let segment = Segment::new(0..count as usize, SEQ);
        let gaps = count - 1;

        let delay = LARGEST_LAG / gaps;
        let below = segment.pixel_delay_ms(1 - delay as i32);
        assert_eq!(largest_lag(below), gaps * (delay - 1), "{count} pixels");
        for ms in [-delay as i32, -delay as i32 - 1, i32::MIN] {
            let clamped = segment.pixel_delay_ms(ms);
            assert_eq!(largest_lag(clamped), gaps * delay, "{count}, {ms} ms");
        }

        // The last pixel of a spread stops one share short of the total.
        let share = (LARGEST_LAG * 256 + count / 2) / count;
        for total in [-LARGEST_LAG as i32, -LARGEST_LAG as i32 - 1, i32::MIN] {
            let clamped = segment.spread_ms(total);
            assert_eq!(
                largest_lag(clamped),
                (gaps * share) >> 8,
                "{count}, {total} ms spread"
            );
        }
    }
}

#[test]
fn a_segment_of_one_pixel_never_lags_and_one_of_none_is_no_trouble() {
    for ms in [30, -30, i32::MAX, i32::MIN] {
        let one = Segment::new(0..1, SEQ);
        assert_eq!(playheads::<PIXELS>(one.pixel_delay_ms(ms)), [0], "{ms} ms");
        assert_eq!(playheads::<PIXELS>(one.spread_ms(ms)), [0], "{ms} ms");

        let none = Segment::new(0..0, SEQ);
        assert_eq!(playheads::<PIXELS>(none.pixel_delay_ms(ms)), [0; 0]);
        assert_eq!(playheads::<PIXELS>(none.spread_ms(ms)), [0; 0]);
    }
}

#[test]
fn a_negative_delay_is_the_mirror_image_of_the_positive_one_in_every_frame() {
    // There are pixels on both sides of the segment, so an index counted along the strip would
    // show.
    let segment = Segment::new(2..9, SEQ);

    for (sequence, is_finite) in [
        (&WIPE as &Sequence, true),
        (&THREE_COLORS, true),
        (&ENDLESS, false),
    ] {
        // Over seven pixels, 4 ms and 100 ms leave a fraction for the pixel loop to drop, which
        // it has to do alike in both directions.
        for total in [4, 100, 210] {
            let mut seq = loaded(sequence);
            seq.play(0);
            let forward = segment.spread_ms(total);
            let backward = segment.spread_ms(-total);

            // Until the slowest has landed: 1000 ms, and six times 30.
            for now in 0..=1180 {
                let (pixels, hold) = draw(forward, &seq, now);
                let (mut mirrored, mirrored_hold) = draw(backward, &seq, now);
                mirrored[2..9].reverse();
                assert_eq!(pixels, mirrored, "{total} ms spread, at {now}");
                assert_eq!(hold, mirrored_hold, "{total} ms spread, at {now}");
                assert_eq!(
                    finished(forward, &seq, now),
                    finished(backward, &seq, now),
                    "{total} ms spread, at {now}"
                );
            }
            assert_eq!(finished(backward, &seq, 1180), is_finite);
        }
    }
}

#[test]
fn the_longest_delay_is_exact_however_far_the_animation_has_played() {
    // Either side of where 32 bits run out and of where 64 do, and in between.
    let positions = [
        i64::MIN,
        i64::MIN + 3,
        i64::from(i32::MIN) - 1,
        i64::from(i32::MIN),
        i64::from(i32::MIN) + 3,
        -(1 << 30),
        -1,
        0,
        1,
        LARGEST_LAG,
        1 << 30,
        i64::from(i32::MAX) - 3,
        i64::from(i32::MAX),
        i64::from(i32::MAX) + 1,
        60 * MS_PER_DAY as i64,
        i64::MAX - 3,
        i64::MAX,
    ];

    for (sequence, loop_ms) in [
        (&ENDLESS as &Sequence, Some(777)),
        (&THREE_COLORS, None),
        (&WIPE, None),
    ] {
        for position in positions {
            for delay in [i32::MAX, i32::MIN] {
                let mut seq = loaded(sequence);
                seq.play(5);
                let now = 5_u64.wrapping_add_signed(position);
                let segment = Segment::new(0..PIXELS, SEQ).pixel_delay_ms(delay);

                let lags = (0..10).map(|i| LARGEST_LAG / 9 * if delay < 0 { 9 - i } else { i });
                let expected: Vec<_> = lags
                    .map(|lag| i128::from(position) - i128::from(lag))
                    .map(|place| drawn(shown_at(sequence, loop_ms, place), 255))
                    .collect();
                let (pixels, _) = draw(segment, &seq, now);
                assert_eq!(pixels[..], expected, "{position} ms after its start");

                let landed = loop_ms.is_none() && position > LARGEST_LAG;
                assert_eq!(finished(segment, &seq, now), landed, "after {position} ms");
            }
        }
    }
}

// What a segment shows

#[test]
fn a_segment_in_step_shows_the_sample_of_its_sequencer() {
    fn same(seq: &Sequencer<SequenceBuf<2>>, now: u64) {
        let mut pixels = [[0; 4]; PIXELS];
        let hold = strip_with(Segment::new(0..PIXELS, SEQ)).render(
            &mut pixels,
            std::slice::from_ref(seq),
            now,
        );
        let sample = seq.sample(now);
        assert_eq!(pixels, [drawn(sample.color, 255); PIXELS], "at {now}");
        assert_eq!(hold, sample.hold, "at {now}");
    }

    let mut seq = Sequencer::with_storage();
    same(&seq, 0);
    seq.play(0);
    same(&seq, 500);

    for sequence in [&ENDLESS as &Sequence, &THREE_COLORS] {
        seq.load(sequence);
        seq.seek(-300);
        same(&seq, 0);
        seq.play(0);
        for now in (0..2000).step_by(7) {
            same(&seq, now);
        }
        seq.pause(750);
        same(&seq, 9999);
    }

    seq.load_owned(
        SequenceBuilder::new()
            .hold(Color::BLUE, 300)
            .fade_to(Color::RED, 200, Transition::EaseIn)
            .build()
            .unwrap(),
    );
    seq.play(0);
    for now in (0..1000).step_by(7) {
        same(&seq, now);
    }
}

#[test]
fn a_color_fn_is_asked_about_the_playhead_index_and_count_of_each_pixel() {
    // Away from pixel 0, so an index counted along the strip would show.
    let segment = Segment::new(3..8, SEQ).color_fn(recording);
    let mut seq = loaded(&ENDLESS);
    seq.play(0);
    let playhead = seq.playhead(1000);
    assert_eq!(playhead, 223);

    for delay in [30, -30] {
        let (pixels, hold) = draw(segment.pixel_delay_ms(delay), &seq, 1000);
        assert_eq!(hold, Hold::Changing);

        let expected: Vec<Call> = (0..5)
            .map(|index| Call {
                playhead_ms: playhead - 30 * i32::from(if delay < 0 { 4 - index } else { index }),
                index,
                count: 5,
            })
            .collect();
        assert_eq!(CALLS.take(), expected, "{delay} ms per pixel");

        for (i, pixel) in pixels.into_iter().enumerate() {
            let color = if (3..8).contains(&i) {
                Color::GREEN
            } else {
                Color::BLACK
            };
            assert_eq!(pixel, drawn(color, 255), "pixel {i}");
        }
    }
}

#[test]
fn with_nothing_loaded_a_color_fn_gets_the_time_since_play() {
    const LOOP: u64 = 1 << 29;
    let mut seq = Sequencer::new();
    seq.play(5000);
    let segment = Segment::new(0..PIXELS, SEQ).color_fn(recording);

    for elapsed in [
        0,
        1,
        400,
        5 * MS_PER_DAY,
        LOOP - 1,
        LOOP,
        LOOP + 400,
        3 * LOOP + 7,
    ] {
        let (_, hold) = draw(segment, &seq, 5000 + elapsed);
        assert_eq!(hold, Hold::Changing);
        let playhead = CALLS.take()[0].playhead_ms;
        assert_eq!(playhead as u64, elapsed % LOOP, "after {elapsed} ms");
        assert!(!finished(segment, &seq, 5000 + elapsed));
    }
}

#[test]
fn with_nothing_loaded_a_segment_is_black_and_never_changes() {
    let mut seq = Sequencer::new();
    seq.play(5000);
    let segment = Segment::new(0..PIXELS, SEQ).pixel_delay_ms(20);

    let (pixels, hold) = draw(segment, &seq, 6234);
    assert_eq!(pixels, [[0; 4]; PIXELS]);
    assert_eq!(hold, Hold::Forever);
    assert!(!finished(segment, &seq, 6234));
}

#[test]
fn a_segment_whose_sequencer_stands_still_never_changes() {
    let segment = Segment::new(0..PIXELS, SEQ);
    for segment in [segment, segment.color_fn(always_changing)] {
        let mut seq = loaded(&BREATHE);
        assert_eq!(draw(segment, &seq, 500).1, Hold::Forever, "never played");
        seq.play(0);
        assert_eq!(draw(segment, &seq, 500).1, Hold::Changing, "playing");
        seq.pause(500);
        assert_eq!(draw(segment, &seq, 900).1, Hold::Forever, "paused");
        seq.seek(250);
        assert_eq!(draw(segment, &seq, 900).1, Hold::Forever, "moved");
    }
}

// Finishing

#[test]
fn a_segment_finishes_when_its_last_pixel_lands_whichever_that_is() {
    let mut seq = loaded(&WIPE);
    seq.play(0);

    for delay in [30, -30] {
        let segment = Segment::new(0..PIXELS, SEQ).pixel_delay_ms(delay);
        let landed = 200 + 9 * 30;
        assert!(!finished(segment, &seq, landed - 1), "{delay} ms per pixel");
        assert!(finished(segment, &seq, landed), "{delay} ms per pixel");
    }
}

#[test]
fn a_segment_with_the_longest_delay_still_finishes() {
    let mut seq = loaded(&WIPE);
    seq.play(777_777);

    for delay in [i32::MAX, i32::MIN] {
        let segment = Segment::new(0..PIXELS, SEQ).pixel_delay_ms(delay);
        assert!(!finished(segment, &seq, 777_777 + 100));
        assert!(finished(segment, &seq, 777_777 + 60 * MS_PER_DAY));
    }
}

#[test]
fn a_color_fn_finishes_when_it_holds_forever_on_a_finite_sequence() {
    let segment = Segment::new(0..PIXELS, SEQ);
    let mut seq = loaded(&WIPE);
    seq.play(0);
    let far = 10 * MS_PER_DAY;
    assert!(!finished(segment.color_fn(always_changing), &seq, far));
    assert!(finished(segment.color_fn(never_changing), &seq, 0));

    seq.load(&ENDLESS);
    seq.play(0);
    assert!(!finished(segment.color_fn(never_changing), &seq, 0));
    assert!(!finished(segment.color_fn(never_changing), &seq, far));
}

#[test]
fn a_segment_that_stands_still_has_not_finished() {
    // Past the end, every pixel shows the landing color and holds forever. But it stands there
    // on purpose, so an application that removes what has finished must not remove it.
    let segment = Segment::new(0..PIXELS, SEQ);
    let mut seq = loaded(&WIPE);
    seq.seek(100_000);
    assert!(!finished(segment, &seq, 0));

    seq.play(0);
    assert!(finished(segment, &seq, 0));
    seq.pause(0);
    assert!(!finished(segment, &seq, 0));
}

#[test]
fn an_endless_sequence_never_finishes() {
    let mut seq = loaded(&ENDLESS);
    seq.play(0);
    let segment = Segment::new(0..PIXELS, SEQ);
    assert!(!finished(segment, &seq, 60 * MS_PER_DAY));
}

// The hash

/// From an independent implementation of lowbias32, so a mistyped constant cannot pass by
/// agreeing with itself.
#[test]
fn a_hash_has_the_values_of_lowbias32() {
    assert_eq!(hash(0), 0);
    assert_eq!(hash(1), 0x6889_90C0);
    assert_eq!(hash(2), 0xD113_2181);
    assert_eq!(hash(0xFFFF_FFFF), 0x6768_824A);
    assert_eq!(hash(0xDEAD_BEEF), 0xE628_C683);
}
