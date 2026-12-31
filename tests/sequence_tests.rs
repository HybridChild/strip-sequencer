use std::num::NonZeroU32;
use strip_sequencer::{
    Color, Hold, Sample, Sequence, SequenceBuf, SequenceBuilder, SequenceError, Transition,
};

const TRANSITIONS: [Transition; 4] = [
    Transition::Linear,
    Transition::EaseIn,
    Transition::EaseOut,
    Transition::EaseInOut,
];

/// The longest a sequence may last, in milliseconds.
const LIMIT: u32 = 1 << 29;

/// A color that stays for `ms` more milliseconds.
fn held(color: Color, ms: u32) -> Sample {
    let hold = Hold::For(NonZeroU32::new(ms).expect("a hold of 0 ms is `Changing`"));
    Sample { color, hold }
}

/// A color in the middle of a fade.
fn fading(color: Color) -> Sample {
    Sample {
        color,
        hold: Hold::Changing,
    }
}

/// A color that never changes again.
fn landed(color: Color) -> Sample {
    Sample {
        color,
        hold: Hold::Forever,
    }
}

/// Red at `level`, which a fade from black to red passes through.
fn red(level: u16) -> Color {
    Color::rgb(level, 0, 0)
}

/// The rule that a sequence breaks, or `None` if it can be built.
fn broken_rule<const N: usize>(builder: SequenceBuilder<N>) -> Option<SequenceError> {
    builder.build().err()
}

// The hold

#[test]
fn the_smallest_hold_is_the_most_urgent() {
    let mut holds = [
        Hold::Forever,
        Hold::for_ms(500),
        Hold::Changing,
        Hold::for_ms(u32::MAX),
        Hold::for_ms(1),
    ];
    holds.sort();

    assert_eq!(
        holds,
        [
            Hold::Changing,
            Hold::for_ms(1),
            Hold::for_ms(500),
            Hold::for_ms(u32::MAX),
            Hold::Forever,
        ]
    );
}

#[test]
fn a_hold_of_no_time_is_changing() {
    assert_eq!(Hold::for_ms(0), Hold::Changing);
    assert_eq!(Hold::for_ms(1), Hold::For(NonZeroU32::MIN));
}

// The two forms of a sequence

#[test]
fn unused_room_changes_nothing_a_sequence_shows() {
    let exact = SequenceBuilder::<2>::new()
        .fade_to(Color::RED, 300, Transition::Linear)
        .hold(Color::BLUE, 200)
        .build()
        .unwrap();
    let roomy = SequenceBuilder::<9>::new()
        .fade_to(Color::RED, 300, Transition::Linear)
        .hold(Color::BLUE, 200)
        .build()
        .unwrap();

    // Both ways to get a `&Sequence`, which is what makes the two comparable.
    let exact: &Sequence = &exact;
    let roomy: &Sequence = roomy.as_ref();
    for playhead in -1000..=1000 {
        assert_eq!(roomy.at(playhead), exact.at(playhead), "at {playhead}");
    }
}

#[test]
fn a_step_takes_16_bytes_and_a_sequence_no_more_than_its_own_steps_need() {
    assert_eq!(
        size_of::<SequenceBuf<3>>() - size_of::<SequenceBuf<2>>(),
        16
    );
}

// Endless: the timeline is a ring

static RED_THEN_BLACK: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RED, 500)
    .hold(Color::BLACK, 500)
    .build_const();

#[test]
fn a_step_holds_to_its_own_end_and_the_next_begins_there() {
    assert_eq!(RED_THEN_BLACK.at(0), held(Color::RED, 500));
    assert_eq!(RED_THEN_BLACK.at(499), held(Color::RED, 1));
    assert_eq!(RED_THEN_BLACK.at(500), held(Color::BLACK, 500));
    assert_eq!(RED_THEN_BLACK.at(999), held(Color::BLACK, 1));
    assert_eq!(RED_THEN_BLACK.at(1000), held(Color::RED, 500));
}

#[test]
fn an_endless_sequence_goes_on_before_its_start_however_far() {
    assert_eq!(RED_THEN_BLACK.at(-1), held(Color::BLACK, 1));
    assert_eq!(RED_THEN_BLACK.at(-500), held(Color::BLACK, 500));
    assert_eq!(RED_THEN_BLACK.at(-501), held(Color::RED, 1));
    assert_eq!(RED_THEN_BLACK.at(-1000), held(Color::RED, 500));

    // Adding one loop to a negative remainder would pass the lines above, and fail these.
    assert_eq!(RED_THEN_BLACK.at(-1_000_000_007), held(Color::BLACK, 7));
    assert_eq!(RED_THEN_BLACK.at(i32::MIN), held(Color::RED, 148));
    assert_eq!(RED_THEN_BLACK.at(i32::MAX), held(Color::BLACK, 353));
}

/// In a loop of one step, the hold is what is left of the loop, so it shows where in the loop
/// the playhead has landed.
#[test]
fn a_playhead_wraps_exactly_in_a_loop_of_any_length() {
    for loop_ms in [1, 2, 777, 1000, LIMIT] {
        let sequence = SequenceBuilder::<1>::new()
            .hold(Color::RED, loop_ms)
            .build()
            .unwrap();
        let wide = i64::from(loop_ms);
        // Around each of these the position starts again, or the playhead changes sign or runs
        // out of its type.
        for about in [
            0,
            wide,
            -wide,
            3 * wide,
            -3 * wide,
            i32::MIN.into(),
            i32::MAX.into(),
        ] {
            for playhead in about - 2..=about + 2 {
                let Ok(narrow) = i32::try_from(playhead) else {
                    continue;
                };
                let left = wide - playhead.rem_euclid(wide);
                assert_eq!(
                    sequence.at(narrow),
                    held(Color::RED, left as u32),
                    "at {playhead} in a loop of {loop_ms} ms"
                );
            }
        }
    }
}

#[test]
fn whole_loops_away_an_endless_sequence_shows_the_same() {
    const LOOP: i32 = 70 + 130 + 300;
    static SEQUENCE: SequenceBuf<3> = SequenceBuilder::new()
        .hold(Color::RED, 70)
        .fade_to(Color::BLUE, 130, Transition::Linear)
        .fade_to(Color::GREEN, 300, Transition::EaseInOut)
        .build_const();

    for playhead in 0..LOOP {
        for loops in [-4_000_000, -3, -1, 1, 2, 4_000_000] {
            assert_eq!(
                SEQUENCE.at(playhead + loops * LOOP),
                SEQUENCE.at(playhead),
                "at {playhead}, {loops} loops away"
            );
        }
    }
}

#[test]
fn the_first_step_of_an_endless_sequence_fades_from_the_last() {
    static BREATHE: SequenceBuf<2> = SequenceBuilder::new()
        .fade_to(Color::RED, 1000, Transition::Linear)
        .fade_to(Color::BLACK, 1000, Transition::Linear)
        .build_const();

    assert_eq!(BREATHE.at(0), fading(Color::BLACK));
    assert_eq!(BREATHE.at(500), fading(red(32767)));
    assert_eq!(BREATHE.at(1000), fading(Color::RED));
    assert_eq!(BREATHE.at(1500), fading(red(32768)));
    assert_eq!(BREATHE.at(-500), fading(red(32768)));
}

#[test]
fn a_step_of_no_time_is_never_shown_but_the_next_fades_from_it() {
    static LAST: SequenceBuf<2> = SequenceBuilder::new()
        .fade_to(Color::BLUE, 100, Transition::Linear)
        .hold(Color::RED, 0)
        .build_const();

    assert_eq!(LAST.at(0), fading(Color::RED));
    assert_eq!(LAST.at(50), fading(Color::rgb(32768, 0, 32767)));
    assert_eq!(LAST.at(99), fading(Color::rgb(656, 0, 64879)));
    assert_eq!(LAST.at(100), fading(Color::RED));

    static IN_THE_MIDDLE: SequenceBuf<3> = SequenceBuilder::new()
        .hold(Color::GREEN, 100)
        .hold(Color::RED, 0)
        .fade_to(Color::BLACK, 100, Transition::Linear)
        .build_const();

    assert_eq!(IN_THE_MIDDLE.at(99), held(Color::GREEN, 1));
    assert_eq!(IN_THE_MIDDLE.at(100), fading(Color::RED));
    assert_eq!(IN_THE_MIDDLE.at(150), fading(red(32768)));
}

// Finite: the timeline is a line

#[test]
fn a_wipe_waits_in_its_start_color_fades_once_and_stays() {
    static WIPE: SequenceBuf<1> = SequenceBuilder::new()
        .start_color(Color::BLACK)
        .fade_to(Color::GREEN, 200, Transition::Linear)
        .landing_color(Color::GREEN)
        .repeat(1)
        .build_const();

    // Before the start, the hold is the time until it.
    assert_eq!(WIPE.at(i32::MIN), held(Color::BLACK, 2_147_483_648));
    assert_eq!(WIPE.at(-30_000), held(Color::BLACK, 30_000));
    assert_eq!(WIPE.at(-1), held(Color::BLACK, 1));

    assert_eq!(WIPE.at(0), fading(Color::BLACK));
    assert_eq!(WIPE.at(100), fading(Color::rgb(0, 32767, 0)));

    assert_eq!(WIPE.at(200), landed(Color::GREEN));
    assert_eq!(WIPE.at(i32::MAX), landed(Color::GREEN));
}

#[test]
fn the_start_and_landing_colors_need_not_be_those_of_a_step() {
    static SEQUENCE: SequenceBuf<1> = SequenceBuilder::new()
        .start_color(Color::BLUE)
        .hold(Color::RED, 100)
        .landing_color(Color::GREEN)
        .repeat(1)
        .build_const();

    assert_eq!(SEQUENCE.at(-1), held(Color::BLUE, 1));
    assert_eq!(SEQUENCE.at(0), held(Color::RED, 100));
    assert_eq!(SEQUENCE.at(100), landed(Color::GREEN));
}

#[test]
fn left_out_the_start_color_is_black_and_the_landing_color_that_of_the_last_step() {
    fn fades() -> SequenceBuilder<2> {
        SequenceBuilder::new()
            .fade_to(Color::RED, 100, Transition::Linear)
            .fade_to(Color::GREEN, 100, Transition::Linear)
            .repeat(1)
    }

    let neither = fades().build().unwrap();
    assert_eq!(neither.at(-5), held(Color::BLACK, 5));
    assert_eq!(neither.at(0), fading(Color::BLACK));
    assert_eq!(neither.at(200), landed(Color::GREEN));

    let start_only = fades().start_color(Color::BLUE).build().unwrap();
    assert_eq!(start_only.at(-5), held(Color::BLUE, 5));
    assert_eq!(start_only.at(200), landed(Color::GREEN));

    let landing_only = fades().landing_color(Color::BLUE).build().unwrap();
    assert_eq!(landing_only.at(-5), held(Color::BLACK, 5));
    assert_eq!(landing_only.at(200), landed(Color::BLUE));

    // Black is a color to land on, and does not mean that none was given.
    let black_landing = fades().landing_color(Color::BLACK).build().unwrap();
    assert_eq!(black_landing.at(200), landed(Color::BLACK));
}

#[test]
fn only_the_first_pass_begins_at_the_start_color() {
    static TWICE: SequenceBuf<2> = SequenceBuilder::new()
        .start_color(Color::GREEN)
        .fade_to(Color::RED, 100, Transition::Linear)
        .fade_to(Color::BLACK, 100, Transition::Linear)
        .repeat(2)
        .build_const();

    assert_eq!(TWICE.at(0), fading(Color::GREEN));
    assert_eq!(TWICE.at(50), fading(Color::rgb(32767, 32768, 0)));
    assert_eq!(TWICE.at(200), fading(Color::BLACK));
    assert_eq!(TWICE.at(250), fading(red(32767)));
    assert_eq!(TWICE.at(399).hold, Hold::Changing);
    assert_eq!(TWICE.at(400), landed(Color::BLACK));
}

#[test]
fn an_alert_flashes_three_times_and_goes_dark() {
    static ALERT: SequenceBuf<2> = SequenceBuilder::new()
        .hold(Color::RED, 120)
        .hold(Color::BLACK, 120)
        .repeat(3)
        .build_const();

    for pass in 0..3 {
        let start = pass * 240;
        assert_eq!(ALERT.at(start), held(Color::RED, 120), "pass {pass}");
        assert_eq!(ALERT.at(start + 239), held(Color::BLACK, 1), "pass {pass}");
    }
    assert_eq!(ALERT.at(720), landed(Color::BLACK));
}

#[test]
fn a_finite_sequence_of_no_time_goes_straight_to_its_landing_color() {
    static EDGE: SequenceBuf<1> = SequenceBuilder::new()
        .start_color(Color::BLUE)
        .hold(Color::RED, 0)
        .repeat(3)
        .build_const();

    assert_eq!(EDGE.at(-1), held(Color::BLUE, 1));
    assert_eq!(EDGE.at(0), landed(Color::RED));
}

// Transitions

#[test]
fn every_transition_starts_at_0_ends_at_65535_and_never_steps_backwards() {
    for transition in TRANSITIONS {
        assert_eq!(transition.ease(0), 0, "{transition:?}");
        assert_eq!(transition.ease(65535), 65535, "{transition:?}");

        let mut previous = 0;
        for t in 0..=65535 {
            let eased = transition.ease(t);
            assert!(eased >= previous, "{transition:?} at {t}");
            previous = eased;
        }
    }
}

#[test]
fn every_transition_has_the_shape_its_name_promises() {
    assert_eq!(Transition::Linear.ease(32768), 32768);
    // Halfway, one that starts slowly is a quarter of the way, and one that ends slowly three
    // quarters.
    assert_eq!(Transition::EaseIn.ease(32768), 16384);
    assert_eq!(Transition::EaseOut.ease(32768), 49152);
    assert_eq!(Transition::EaseInOut.ease(16384), 8192);
    assert_eq!(Transition::EaseInOut.ease(32768), 32769);
}

#[test]
fn ease_in_out_ends_the_way_it_starts() {
    for t in 0..=65535 {
        let start = Transition::EaseInOut.ease(t);
        let end = Transition::EaseInOut.ease(65535 - t);
        assert_eq!(start, 65535 - end, "at {t}");
    }
}

/// In a fade of 65535 ms from black to red, the level of red is the curve itself, so every
/// value of it can be compared.
#[test]
fn a_fade_follows_the_curve_of_its_transition() {
    for transition in TRANSITIONS {
        // Finite, so that it fades from black. An endless one would fade from red to red.
        let fade = SequenceBuilder::<1>::new()
            .fade_to(Color::RED, 65535, transition)
            .repeat(1)
            .build()
            .unwrap();
        for t in 0..65535 {
            assert_eq!(
                fade.at(t.into()),
                fading(red(transition.ease(t))),
                "{transition:?} at {t}"
            );
        }
        assert_eq!(fade.at(65535), landed(Color::RED), "{transition:?}");
    }
}

/// Up to here the progress of a fade is worked out from every millisecond. Above it, both numbers
/// are halved to stay within 32 bits.
#[test]
fn a_fade_of_65536_ms_moves_in_every_one_of_them() {
    static FADE: SequenceBuf<1> = SequenceBuilder::new()
        .fade_to(Color::RED, 65536, Transition::Linear)
        .repeat(1)
        .build_const();

    for playhead in 1..65536 {
        assert_eq!(FADE.at(playhead), fading(red(playhead as u16 - 1)));
    }
}

#[test]
fn a_fade_of_many_minutes_never_steps_backwards_and_reaches_its_color() {
    const MS: i32 = 1_000_000;
    static FADE: SequenceBuf<1> = SequenceBuilder::new()
        .fade_to(Color::RED, MS as u32, Transition::Linear)
        .repeat(1)
        .build_const();

    assert_eq!(FADE.at(0), fading(Color::BLACK));
    assert_eq!(FADE.at(MS / 2), fading(red(32767)));

    let mut level = 0;
    for playhead in 0..MS {
        let sample = FADE.at(playhead);
        // Only ever upwards, so a step backwards runs past the end without finding the color.
        while sample != fading(red(level)) {
            assert!(level < 65535, "stepped backwards at {playhead}");
            level += 1;
        }
    }
    assert!(level >= 65533, "ended at {level}, short of the color");
}

// The rules

#[test]
fn a_sequence_needs_a_step() {
    let empty = SequenceBuilder::<1>::new;

    assert_eq!(broken_rule(empty()), Some(SequenceError::NoSteps));
    assert_eq!(broken_rule(empty().repeat(2)), Some(SequenceError::NoSteps));
}

#[test]
fn a_sequence_takes_as_many_steps_as_it_has_room_for_and_no_more() {
    fn check<const N: usize>() {
        let mut builder = SequenceBuilder::<N>::new();
        for _ in 0..N - 1 {
            builder = builder.hold(Color::RED, 10);
        }
        let full = builder.hold(Color::BLUE, 10).build().unwrap();
        assert_eq!(full.at(N as i32 * 10 - 1), held(Color::BLUE, 1), "{N}");

        let mut builder = SequenceBuilder::<N>::new();
        for _ in 0..N + 1 {
            builder = builder.hold(Color::RED, 10);
        }
        assert_eq!(broken_rule(builder), Some(SequenceError::TooManySteps));
    }

    check::<1>();
    check::<2>();
    check::<8>();
    check::<256>(); // more than a byte can count
}

#[test]
fn a_hold_may_take_no_time_but_a_fade_may_not() {
    // Finite, because an endless sequence has to take some time as a whole.
    let hold = SequenceBuilder::<1>::new().hold(Color::RED, 0).repeat(1);
    assert_eq!(broken_rule(hold), None);

    for transition in TRANSITIONS {
        let fade = SequenceBuilder::<1>::new()
            .fade_to(Color::RED, 0, transition)
            .repeat(1);
        assert_eq!(
            broken_rule(fade),
            Some(SequenceError::ZeroDurationFade),
            "{transition:?}"
        );
    }
}

#[test]
fn a_finite_sequence_plays_at_least_once() {
    let never = SequenceBuilder::<1>::new().hold(Color::RED, 10).repeat(0);
    assert_eq!(broken_rule(never), Some(SequenceError::ZeroRepeatCount));
}

#[test]
fn an_endless_sequence_takes_neither_a_start_nor_a_landing_color() {
    fn endless() -> SequenceBuilder<1> {
        SequenceBuilder::new().hold(Color::RED, 10)
    }

    // Black too, which is what an unset color defaults to.
    for color in [Color::GREEN, Color::BLACK] {
        assert_eq!(
            broken_rule(endless().start_color(color)),
            Some(SequenceError::StartColorOnEndless)
        );
        assert_eq!(
            broken_rule(endless().landing_color(color)),
            Some(SequenceError::LandingColorOnEndless)
        );
    }

    // Whether it is endless is only known at the end, so the calls can come in any order.
    let finite = endless().landing_color(Color::GREEN).repeat(1);
    assert_eq!(broken_rule(finite), None);
}

#[test]
fn an_endless_sequence_takes_some_time() {
    let one = SequenceBuilder::<1>::new().hold(Color::RED, 0);
    assert_eq!(broken_rule(one), Some(SequenceError::ZeroLengthLoop));

    let instant = || SequenceBuilder::<2>::new().hold(Color::RED, 0);
    assert_eq!(
        broken_rule(instant().hold(Color::BLUE, 0)),
        Some(SequenceError::ZeroLengthLoop)
    );
    assert_eq!(broken_rule(instant().hold(Color::BLUE, 1)), None);
}

#[test]
fn a_loop_lasts_at_most_2_to_the_29_ms() {
    let one = |ms| broken_rule(SequenceBuilder::<1>::new().hold(Color::RED, ms));
    assert_eq!(one(LIMIT), None);
    assert_eq!(one(LIMIT + 1), Some(SequenceError::TooLong));

    let two = |a, b| {
        broken_rule(
            SequenceBuilder::<2>::new()
                .hold(Color::RED, a)
                .hold(Color::RED, b),
        )
    };
    assert_eq!(two(LIMIT / 2, LIMIT / 2), None);
    assert_eq!(two(LIMIT / 2, LIMIT / 2 + 1), Some(SequenceError::TooLong));
    // These add up to 2^32, which is 0 in 32 bits.
    assert_eq!(two(1 << 31, 1 << 31), Some(SequenceError::TooLong));
}

#[test]
fn every_pass_counts_towards_the_length_of_a_finite_sequence() {
    let repeated = |ms, times| {
        broken_rule(
            SequenceBuilder::<1>::new()
                .hold(Color::RED, ms)
                .repeat(times),
        )
    };
    assert_eq!(repeated(1 << 20, 512), None);
    assert_eq!(repeated(1 << 20, 513), Some(SequenceError::TooLong));
    assert_eq!(repeated(LIMIT, 1), None);
    assert_eq!(repeated(LIMIT, 2), Some(SequenceError::TooLong));

    // In 32 bits the first of these is 0 and the second 2^17, which would both be short enough.
    assert_eq!(repeated(1 << 17, 32768), Some(SequenceError::TooLong));
    assert_eq!(repeated(1 << 17, 32769), Some(SequenceError::TooLong));
    assert_eq!(repeated(u32::MAX, u16::MAX), Some(SequenceError::TooLong));
}

#[test]
fn the_longest_sequence_there_is_shows_the_right_color_at_its_far_end() {
    static LONGEST: SequenceBuf<2> = SequenceBuilder::new()
        .hold(Color::RED, LIMIT / 2)
        .hold(Color::BLUE, LIMIT / 2)
        .repeat(1)
        .build_const();

    assert_eq!(LONGEST.at(LIMIT as i32 - 1), held(Color::BLUE, 1));
    assert_eq!(LONGEST.at(LIMIT as i32), landed(Color::BLUE));
}

#[test]
fn every_broken_rule_is_explained() {
    let red = || SequenceBuilder::<1>::new().hold(Color::RED, 10);
    let explained = [
        (
            broken_rule(SequenceBuilder::<1>::new()),
            "a sequence needs at least one step",
        ),
        (
            broken_rule(red().hold(Color::RED, 10)),
            "there are more steps than the sequence has room for",
        ),
        (
            broken_rule(SequenceBuilder::<1>::new().fade_to(Color::RED, 0, Transition::Linear)),
            "a fade must last at least 1 ms",
        ),
        (
            broken_rule(red().repeat(0)),
            "a sequence must play at least once; for an endless one, leave out repeat()",
        ),
        (
            broken_rule(red().start_color(Color::RED)),
            "an endless sequence has no start, so it takes no start_color()",
        ),
        (
            broken_rule(red().landing_color(Color::RED)),
            "an endless sequence has no end, so it takes no landing_color()",
        ),
        (
            broken_rule(SequenceBuilder::<1>::new().hold(Color::RED, 0)),
            "an endless sequence must last at least 1 ms",
        ),
        (
            broken_rule(SequenceBuilder::<1>::new().hold(Color::RED, LIMIT + 1)),
            "a sequence must last at most 2^29 ms, with all its repeats",
        ),
    ];

    for (error, message) in explained {
        let error: Box<dyn std::error::Error> = error.expect(message).into();
        assert_eq!(error.to_string(), message);
    }
}

#[test]
#[should_panic(expected = "a fade must last at least 1 ms")]
fn build_const_panics_with_the_rule_that_is_broken() {
    let _ = SequenceBuilder::<1>::new()
        .fade_to(Color::RED, 0, Transition::Linear)
        .build_const();
}
