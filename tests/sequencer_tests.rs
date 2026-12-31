use std::sync::Mutex;
use strip_sequencer::{
    Color, Hold, Sample, Sequence, SequenceBuf, SequenceBuilder, Sequencer, Transition,
};

/// The longest a sequence may last, in milliseconds.
const LIMIT: u32 = 1 << 29;

/// How far from 0 the playhead of a finite sequence goes, in milliseconds.
const FURTHEST: i32 = 1 << 30;

const MS_PER_DAY: i64 = 24 * 60 * 60 * 1000;

/// A loop of 777 ms, which divides neither a power of two nor a day.
static ENDLESS: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RED, 400)
    .fade_to(Color::GREEN, 377, Transition::Linear)
    .build_const();

static WIPE: SequenceBuf<1> = SequenceBuilder::new()
    .start_color(Color::BLACK)
    .fade_to(Color::GREEN, 200, Transition::Linear)
    .landing_color(Color::GREEN)
    .repeat(1)
    .build_const();

/// Long enough that no test that counts in seconds reaches its end.
static LONG: SequenceBuf<1> = SequenceBuilder::new()
    .hold(Color::RED, 100_000)
    .landing_color(Color::GREEN)
    .repeat(1)
    .build_const();

/// How far a sequence has played, where a playhead is most likely to go wrong: either side of 0,
/// of a loop and of `FURTHEST`, where 32 bits run out, and far beyond.
const POSITIONS: [i64; 27] = [
    -(1 << 40),
    -(1 << 32) - 1,
    -(1 << 31) - 1,
    -(1 << 31),
    -(FURTHEST as i64) - 1,
    -(FURTHEST as i64),
    -778,
    -777,
    -1,
    0,
    1,
    776,
    777,
    778,
    777 * 1000 + 5,
    LIMIT as i64,
    FURTHEST as i64,
    FURTHEST as i64 + 1,
    (1 << 31) - 1,
    1 << 31,
    (1 << 31) + 1,
    (1 << 32) - 1,
    1 << 32,
    (1 << 32) + 1,
    60 * MS_PER_DAY,
    1 << 40,
    1 << 62,
];

/// Black that never changes again, which is what shows with nothing loaded.
const NOTHING: Sample = Sample {
    color: Color::BLACK,
    hold: Hold::Forever,
};

/// A sequencer that has loaded `sequence`, and stands at 0.
fn loaded(sequence: &'static Sequence) -> Sequencer {
    let mut seq = Sequencer::new();
    seq.load(sequence);
    seq
}

/// The place of `position` in a loop, worked out with the division that the crate avoids.
fn in_loop(position: i64, loop_ms: u32) -> i32 {
    position.rem_euclid(loop_ms.into()) as i32
}

// Loading

#[test]
fn a_new_sequencer_stands_at_0_and_shows_nothing() {
    let seq = Sequencer::new();

    assert!(!seq.is_playing());
    for now in [0, 1234, 1 << 40, u64::MAX] {
        assert_eq!(seq.playhead(now), 0, "at {now}");
        assert_eq!(seq.sample(now), NOTHING, "at {now}");
    }
}

#[test]
fn a_sequence_that_is_loaded_stands_at_its_start() {
    let mut seq = loaded(&LONG);
    seq.play(1000);
    assert_eq!(seq.playhead(3500), 2500);

    seq.load(&ENDLESS);
    assert!(!seq.is_playing());
    for now in [3500, 9999, 0] {
        assert_eq!(seq.playhead(now), 0, "at {now}");
    }

    // Also after a seek, which leaves the sequencer standing somewhere else.
    seq.seek(-4000);
    seq.load(&WIPE);
    assert_eq!(seq.playhead(0), 0);
}

// Playing, pausing and seeking

#[test]
fn the_playhead_through_six_calls() {
    let mut seq = Sequencer::new();
    seq.load(&LONG);
    assert_eq!(seq.playhead(1000), 0);
    seq.play(1000);
    assert_eq!(seq.playhead(1300), 300);
    seq.pause(1500);
    assert_eq!(seq.playhead(9999), 500);
    seq.play(4000);
    assert_eq!(seq.playhead(4200), 700);
    seq.seek(2000);
    assert_eq!(seq.playhead(5000), 2000);
    seq.play(6000);
    assert_eq!(seq.playhead(6100), 2100);
}

#[test]
fn an_animation_goes_on_exactly_where_it_was_paused() {
    for sequence in [&LONG as &Sequence, &ENDLESS] {
        let mut seq = loaded(sequence);
        seq.play(50);

        let mut now = 50;
        for i in 0..40 {
            now += 37 * i + 11;
            let playhead = seq.playhead(now);
            seq.pause(now);
            assert!(!seq.is_playing());
            assert_eq!(seq.playhead(now), playhead, "pause {i}");
            assert_eq!(seq.playhead(now + 123_456), playhead, "pause {i}");

            now += 1000 + 61 * i;
            seq.play(now);
            assert!(seq.is_playing());
            assert_eq!(seq.playhead(now), playhead, "pause {i}");
        }
    }
}

#[test]
fn a_pause_keeps_a_position_that_the_playhead_cannot_show() {
    let mut seq = loaded(&ENDLESS);
    seq.play(0);
    seq.pause((1 << 40) + 123);
    seq.play(5);
    assert_eq!(seq.playhead(1005), in_loop((1 << 40) + 1123, 777));

    // Had the pause kept the playhead, the wipe would start 2^30 ms too early.
    let mut seq = loaded(&WIPE);
    seq.seek(i32::MIN);
    seq.play(0);
    seq.pause(1000);
    assert_eq!(seq.playhead(1000), -FURTHEST);
    seq.play(0);
    assert_eq!(seq.playhead((1 << 31) - 1000 + 50), 50);
}

#[test]
fn a_playhead_that_was_set_reads_back() {
    for playhead in [-FURTHEST, -1, 0, 1, 2000, FURTHEST] {
        let mut seq = loaded(&WIPE);
        seq.play(100);
        seq.seek(playhead);
        assert!(!seq.is_playing());
        assert_eq!(seq.playhead(100), playhead);
        assert_eq!(seq.playhead(500_000), playhead);
    }

    // In an endless sequence, as the place in the loop.
    for (playhead, place) in [(-778, 776), (-1, 776), (0, 0), (777, 0), (5000, 338)] {
        let mut seq = loaded(&ENDLESS);
        seq.seek(playhead);
        assert_eq!(seq.playhead(0), place, "after seek({playhead})");
    }
}

#[test]
fn a_playhead_set_to_either_end_of_its_range_can_be_played() {
    for playhead in [i32::MIN, i32::MIN + 5, i32::MAX - 5, i32::MAX] {
        let (furthest, color) = if playhead < 0 {
            (-FURTHEST, Color::BLACK)
        } else {
            (FURTHEST, Color::GREEN)
        };
        let mut wipe = loaded(&WIPE);
        wipe.seek(playhead);
        assert_eq!(wipe.playhead(0), furthest, "after seek({playhead})");
        wipe.play(1000);
        assert_eq!(wipe.playhead(2000), furthest, "after seek({playhead})");
        assert_eq!(wipe.sample(2000).color, color, "after seek({playhead})");

        let position = i64::from(playhead);
        let mut endless = loaded(&ENDLESS);
        endless.seek(playhead);
        assert_eq!(endless.playhead(0), in_loop(position, 777));
        endless.play(1000);
        assert_eq!(endless.playhead(2000), in_loop(position + 1000, 777));
    }
}

#[test]
fn a_repeated_play_or_pause_changes_nothing() {
    let mut seq = loaded(&LONG);
    seq.play(1000);
    seq.play(1700);
    assert!(seq.is_playing());
    assert_eq!(seq.playhead(1700), 700);
    assert_eq!(seq.playhead(2000), 1000);

    seq.pause(2500);
    seq.pause(9000);
    assert!(!seq.is_playing());
    assert_eq!(seq.playhead(9000), 1500);

    // A seek leaves the sequencer standing still, as a pause does.
    seq.seek(42);
    seq.pause(12345);
    assert_eq!(seq.playhead(12345), 42);
}

#[test]
fn a_playhead_before_the_start_plays_toward_it() {
    let mut finite = loaded(&LONG);
    finite.seek(-300);
    finite.play(1000);
    let mut endless = loaded(&ENDLESS);
    endless.seek(-300);
    endless.play(1000);

    for (now, playhead, place) in [
        (1100, -200, 577),
        (1299, -1, 776),
        (1300, 0, 0),
        (1400, 100, 100),
    ] {
        assert_eq!(finite.playhead(now), playhead, "at {now}");
        assert_eq!(endless.playhead(now), place, "at {now}");
    }
}

// The clock

#[test]
fn a_clock_that_steps_back_moves_the_animation_back_by_as_much() {
    let mut seq = loaded(&LONG);
    seq.play(1000);

    assert_eq!(seq.playhead(1500), 500);
    assert_eq!(seq.playhead(1400), 400);
    assert_eq!(seq.playhead(900), -100);
}

#[test]
fn every_clock_reading_has_a_playhead() {
    let readings = [
        0,
        1,
        1000,
        (1 << 63) - 1,
        1 << 63,
        (1 << 63) + 1,
        u64::MAX - 1,
        u64::MAX,
    ];

    for started in readings {
        for now in readings {
            for sought in [i32::MIN, -1, 0, i32::MAX] {
                let at = format!("at {now}, played at {started} from {sought}");
                let position = (now.wrapping_sub(started) as i64).wrapping_add(i64::from(sought));
                let furthest = i64::from(FURTHEST);

                let mut finite = loaded(&WIPE);
                let mut endless = loaded(&ENDLESS);
                let mut empty = Sequencer::new();
                for (seq, playhead) in [
                    (&mut finite, position.clamp(-furthest, furthest) as i32),
                    (&mut endless, in_loop(position, 777)),
                    (&mut empty, in_loop(position, LIMIT)),
                ] {
                    seq.seek(sought);
                    seq.play(started);
                    assert_eq!(seq.playhead(now), playhead, "{at}");
                    let color = seq.sample(now).color;

                    seq.pause(now);
                    assert_eq!(seq.playhead(started), playhead, "{at}");
                    assert_eq!(seq.sample(started).color, color, "{at}");
                }
            }
        }
    }
}

// How far the playhead goes

#[test]
fn the_playhead_of_an_endless_sequence_is_its_exact_place_in_a_loop_of_any_length() {
    for loop_ms in [1, 2, 777, 1000, LIMIT - 1, LIMIT] {
        let mut seq = Sequencer::<SequenceBuf<1>>::with_storage();
        seq.load_owned(
            SequenceBuilder::new()
                .hold(Color::RED, loop_ms)
                .build()
                .unwrap(),
        );
        seq.play(0);

        // Around each of these the loop starts again, or the position changes sign or runs out
        // of 32 bits or of 64.
        let wide = i64::from(loop_ms);
        let edges = [
            wide,
            -wide,
            3 * wide,
            -3 * wide,
            i64::from(u32::MAX),
            wide << 31,
            -(wide << 31),
            wide << 32,
            -(wide << 32),
            i64::MIN + 2,
            i64::MAX - 2,
        ];
        for about in edges.into_iter().chain(POSITIONS) {
            for position in about - 2..=about + 2 {
                assert_eq!(
                    seq.playhead(position as u64),
                    in_loop(position, loop_ms),
                    "{position} ms into a loop of {loop_ms} ms"
                );
            }
        }
    }
}

#[test]
fn the_playhead_of_a_finite_sequence_stops_far_outside_it_and_shows_the_same_there() {
    let started: u64 = 1 << 40;
    let mut seq = loaded(&WIPE);
    seq.play(started);

    for position in POSITIONS {
        let now = started.wrapping_add_signed(position);
        let furthest = i64::from(FURTHEST);
        assert_eq!(
            i64::from(seq.playhead(now)),
            position.clamp(-furthest, furthest)
        );

        let expected = match i32::try_from(position) {
            Ok(playhead) if playhead >= -FURTHEST => WIPE.at(playhead),
            // Far before its start a wipe wakes the device once in 12 days, which is too early
            // and so allowed.
            _ if position < 0 => Sample {
                color: Color::BLACK,
                hold: Hold::for_ms(1 << 30),
            },
            _ => Sample {
                color: Color::GREEN,
                hold: Hold::Forever,
            },
        };
        assert_eq!(seq.sample(now), expected, "{position} ms after its start");
    }
}

#[test]
fn a_wipe_left_playing_for_60_days_stays_on_its_landing_color() {
    let mut seq = loaded(&WIPE);
    seq.play(777_777);

    // Either side of where 2^30, 2^31 and 2^32 ms have passed.
    for day in [0, 1, 12, 13, 24, 25, 49, 50, 60] {
        let sample = seq.sample(777_777 + 200 + day * MS_PER_DAY as u64);
        assert_eq!(sample.color, Color::GREEN, "after {day} days");
        assert_eq!(sample.hold, Hold::Forever, "after {day} days");
    }
}

#[test]
fn with_nothing_loaded_the_playhead_runs_in_the_longest_loop_there_is() {
    let mut seq = Sequencer::new();
    seq.play(5000);
    assert!(seq.is_playing());
    for elapsed in [-1, 0, 1, 999, 20 * MS_PER_DAY, 1 << 40] {
        let now = 5000_u64.wrapping_add_signed(elapsed);
        assert_eq!(seq.playhead(now), in_loop(elapsed, LIMIT));
        assert_eq!(seq.sample(now), NOTHING, "after {elapsed} ms");
    }

    seq.pause(5000 + 20 * MS_PER_DAY as u64);
    seq.play(0);
    assert_eq!(seq.playhead(1), in_loop(20 * MS_PER_DAY + 1, LIMIT));
}

// The sample

#[test]
fn a_sample_is_what_the_sequence_shows_at_the_playhead() {
    let mut endless = loaded(&ENDLESS);
    endless.play(1000);
    let mut finite = loaded(&WIPE);
    finite.seek(-300);
    finite.play(1000);

    for now in 1000..3000 {
        assert_eq!(endless.sample(now), ENDLESS.at(endless.playhead(now)));
        assert_eq!(finite.sample(now), WIPE.at(finite.playhead(now)));
    }
}

#[test]
fn what_stands_still_never_changes() {
    let still = |seq: &Sequencer, playhead| {
        let expected = Sample {
            color: ENDLESS.at(playhead).color,
            hold: Hold::Forever,
        };
        assert_eq!(seq.sample(0), expected, "at {playhead}");
        assert_eq!(seq.sample(123_456), expected, "at {playhead}");
    };

    let mut seq = loaded(&ENDLESS);
    still(&seq, 0);
    seq.play(1000);
    seq.pause(1600);
    still(&seq, 600);
    seq.seek(500);
    still(&seq, 500);
}

// Borrowing a sequence and owning one

#[test]
fn a_sequence_plays_the_same_owned_as_borrowed() {
    let mut owning = Sequencer::<SequenceBuf<2>>::with_storage();
    owning.play(700);
    owning.load_owned(
        SequenceBuilder::new()
            .hold(Color::RED, 400)
            .fade_to(Color::GREEN, 377, Transition::Linear)
            .build()
            .unwrap(),
    );
    let mut borrowing = loaded(&ENDLESS);
    assert!(!owning.is_playing());
    assert_eq!(owning.playhead(900), 0);

    owning.play(1000);
    borrowing.play(1000);
    for now in 0..3000 {
        assert_eq!(owning.playhead(now), borrowing.playhead(now), "at {now}");
        assert_eq!(owning.sample(now), borrowing.sample(now), "at {now}");
    }
}

#[test]
fn a_sequencer_with_room_for_one_step_can_borrow_a_sequence_of_two() {
    let mut seq = Sequencer::<SequenceBuf<1>>::with_storage();
    assert_eq!(seq.sample(0), NOTHING);

    seq.load(&ENDLESS);
    seq.play(0);
    for now in [0, 399, 500, 776] {
        assert_eq!(seq.sample(now), ENDLESS.at(now as i32), "at {now}");
    }
}

#[test]
fn a_sequencer_that_only_borrows_has_no_room_for_more_than_the_reference() {
    // The rest is the time, and whether it is playing.
    assert_eq!(size_of::<Sequencer>(), 16 + size_of::<&Sequence>());
}

#[test]
fn sequencers_of_both_kinds_can_sit_in_a_static() {
    static BORROWING: Mutex<[Sequencer; 2]> = Mutex::new([Sequencer::new(), Sequencer::new()]);
    static OWNING: Mutex<Sequencer<SequenceBuf<2>>> = Mutex::new(Sequencer::with_storage());

    let mut borrowing = BORROWING.lock().unwrap();
    borrowing[1].seek(5);
    assert_eq!(borrowing[0].playhead(0), 0);
    assert_eq!(borrowing[1].playhead(0), 5);
    assert_eq!(OWNING.lock().unwrap().playhead(0), 0);
}
