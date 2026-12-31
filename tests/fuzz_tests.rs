//! `SequenceBuilder` and `Sequence::at()` on generated input.
//!
//! Every `i32` is a playhead that may be asked about. `sequence_tests.rs` compares chosen ones
//! with values worked out by hand, and this file asks thousands of sequences nobody wrote for
//! what has to hold for every one of them.
//!
//! The random numbers and what is made of them are those of StripSequencer's `tests/fuzz.cpp`
//! in a build with white, so a seed names the same sequence and the same playheads in both.
//!
//! `STRIP_SEQUENCER_FUZZ_SEED` replays the seed that a failure names, and
//! `STRIP_SEQUENCER_FUZZ_ITERATIONS` runs more of them than the default.

mod common;

use common::channels;
use std::env;
use strip_sequencer::{
    Color, Hold, Sample, SequenceBuf, SequenceBuilder, SequenceError, Transition,
};

/// Room for every kind of step to meet every other, with few enough calls that most inputs
/// still build.
const CAPACITY: usize = 8;

/// The longest a sequence may last, in milliseconds.
const LIMIT: u32 = 1 << 29;

const PLAYHEADS_PER_SEED: usize = 16;

/// The bytes of splitmix64, which everything is drawn from.
struct Random {
    state: u64,
    word: u64,
    bytes_left: u32,
}

impl Random {
    fn new(seed: u64) -> Self {
        Self {
            state: seed,
            word: 0,
            bytes_left: 0,
        }
    }

    fn u8(&mut self) -> u8 {
        if self.bytes_left == 0 {
            self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            self.word = z ^ (z >> 31);
            self.bytes_left = 8;
        }
        let byte = self.word as u8;
        self.word >>= 8;
        self.bytes_left -= 1;
        byte
    }

    fn u16(&mut self) -> u16 {
        u16::from_le_bytes([self.u8(), self.u8()])
    }

    fn u32(&mut self) -> u32 {
        u32::from_le_bytes([self.u8(), self.u8(), self.u8(), self.u8()])
    }

    fn below(&mut self, n: usize) -> usize {
        usize::from(self.u8()) % n
    }

    fn one_of<T: Copy>(&mut self, values: &[T]) -> T {
        values[self.below(values.len())]
    }

    fn color(&mut self) -> Color {
        // Now and then a named color, so that two steps in a row are sometimes the same.
        if self.u8() < 64 {
            return self.one_of(&[
                Color::BLACK,
                Color::RED,
                Color::GREEN,
                Color::BLUE,
                Color::RGB_WHITE,
            ]);
        }
        Color::rgbw(self.u16(), self.u16(), self.u16(), self.u16())
    }

    /// Mostly short, because nearly every sequence would otherwise be too long to build. The
    /// rest are where something changes: 0, which a fade may not last, 65536, above which the
    /// progress of a fade is worked out differently, and the limit.
    fn duration_ms(&mut self) -> u32 {
        match self.u8() {
            0..32 => self.one_of(&[
                0,
                1,
                2,
                65535,
                65536,
                65537,
                LIMIT - 1,
                LIMIT,
                LIMIT + 1,
                u32::MAX,
            ]),
            32..224 => u32::from(self.u16()) % 1000,
            224.. => self.u32() % (1 << 22),
        }
    }

    /// Mostly a few, because many passes of anything but a short loop are too long.
    fn repeats(&mut self) -> u16 {
        match self.u8() {
            0..32 => self.one_of(&[0, 1, 2, 3, u16::MAX]),
            32..224 => 1 + self.below(8) as u16,
            224.. => self.u16(),
        }
    }
}

struct Step {
    color: Color,
    duration_ms: u32,
    is_fade: bool,
}

/// What the builder was told, and the rules and the lookup worked out from it in the plainest
/// way there is: in 64 bits, where nothing wraps or has to be avoided.
#[derive(Default)]
struct Model {
    steps: Vec<Step>,
    repeats: Option<u16>,
    start_color: Option<Color>,
    landing_color: Option<Color>,
}

enum Expected {
    Exactly(Sample),
    /// A color between two others. How far between them is not worked out here.
    Fading {
        from: Color,
        to: Color,
        has_just_begun: bool,
        left_ms: u32,
    },
}

impl Model {
    /// The first rule that is broken, in the order of the variants of `SequenceError`.
    fn broken_rule(&self) -> Option<SequenceError> {
        let is_endless = self.repeats.is_none();
        [
            (self.steps.is_empty(), SequenceError::NoSteps),
            (self.steps.len() > CAPACITY, SequenceError::TooManySteps),
            (
                self.steps
                    .iter()
                    .any(|step| step.is_fade && step.duration_ms == 0),
                SequenceError::ZeroDurationFade,
            ),
            (self.repeats == Some(0), SequenceError::ZeroRepeatCount),
            (
                is_endless && self.start_color.is_some(),
                SequenceError::StartColorOnEndless,
            ),
            (
                is_endless && self.landing_color.is_some(),
                SequenceError::LandingColorOnEndless,
            ),
            (
                is_endless && self.loop_ms() == 0,
                SequenceError::ZeroLengthLoop,
            ),
            (self.total_ms() > LIMIT.into(), SequenceError::TooLong),
        ]
        .into_iter()
        .find_map(|(is_broken, rule)| is_broken.then_some(rule))
    }

    fn loop_ms(&self) -> i64 {
        self.steps
            .iter()
            .map(|step| i64::from(step.duration_ms))
            .sum()
    }

    /// With all repeats, or one loop of an endless sequence.
    fn total_ms(&self) -> i64 {
        self.loop_ms() * i64::from(self.repeats.unwrap_or(1))
    }

    /// What a sequence that broke no rule shows.
    fn at(&self, playhead: i64) -> Expected {
        let last_color = self.steps[self.steps.len() - 1].color;
        let start_color = self.start_color.unwrap_or(Color::BLACK);

        if self.repeats.is_some() && playhead < 0 {
            return Expected::Exactly(Sample {
                color: start_color,
                hold: Hold::for_ms(-playhead as u32),
            });
        }
        if self.repeats.is_some() && playhead >= self.total_ms() {
            return Expected::Exactly(Sample {
                color: self.landing_color.unwrap_or(last_color),
                hold: Hold::Forever,
            });
        }

        let in_loop = playhead.rem_euclid(self.loop_ms());
        let is_first_pass = self.repeats.is_some() && playhead < self.loop_ms();
        let mut from = if is_first_pass {
            start_color
        } else {
            last_color
        };
        let mut begin = 0;
        for step in &self.steps {
            let end = begin + i64::from(step.duration_ms);
            if in_loop < end {
                let left_ms = (end - in_loop) as u32;
                return if step.is_fade {
                    Expected::Fading {
                        from,
                        to: step.color,
                        has_just_begun: in_loop == begin,
                        left_ms,
                    }
                } else {
                    Expected::Exactly(Sample {
                        color: step.color,
                        hold: Hold::for_ms(left_ms),
                    })
                };
            }
            begin = end;
            from = step.color;
        }
        unreachable!("a position in the loop is inside one of its steps")
    }
}

/// Makes the same random calls to a builder and to a model.
///
/// Up to four more than there is room for, so that some sequences have too many steps, and in
/// any order, so that a start color also comes before the `repeat()` that allows it.
fn draw_calls(random: &mut Random) -> (SequenceBuilder<CAPACITY>, Model) {
    let mut builder = SequenceBuilder::new();
    let mut model = Model::default();
    for _ in 0..random.below(CAPACITY + 5) {
        // Mostly steps, and few start and landing colors, because either makes an endless
        // sequence invalid.
        match random.below(13) {
            0..6 => {
                let (color, duration_ms) = (random.color(), random.duration_ms());
                let transition = random.one_of(&[
                    Transition::Linear,
                    Transition::EaseIn,
                    Transition::EaseOut,
                    Transition::EaseInOut,
                ]);
                builder = builder.fade_to(color, duration_ms, transition);
                model.steps.push(Step {
                    color,
                    duration_ms,
                    is_fade: true,
                });
            }
            6..9 => {
                let (color, duration_ms) = (random.color(), random.duration_ms());
                builder = builder.hold(color, duration_ms);
                model.steps.push(Step {
                    color,
                    duration_ms,
                    is_fade: false,
                });
            }
            9..11 => {
                let times = random.repeats();
                builder = builder.repeat(times);
                model.repeats = Some(times);
            }
            11 => {
                let color = random.color();
                builder = builder.start_color(color);
                model.start_color = Some(color);
            }
            _ => {
                let color = random.color();
                builder = builder.landing_color(color);
                model.landing_color = Some(color);
            }
        }
    }
    (builder, model)
}

/// Draws a playhead from where the lookup makes a decision: the ends of the type, either side
/// of a step in passes around the first and the last, the end of the last pass, and near 0.
/// Sometimes it is any number at all.
fn draw_playhead(random: &mut Random, model: &Model) -> i32 {
    let playhead = match random.below(8) {
        0 => {
            return random.one_of(&[i32::MIN, i32::MIN + 1, -1, 0, 1, i32::MAX - 1, i32::MAX]);
        }
        1..4 => {
            let steps = random.below(model.steps.len() + 1);
            let edge: i64 = model.steps[..steps]
                .iter()
                .map(|step| i64::from(step.duration_ms))
                .sum();
            let passes = model.repeats.map_or(3, i64::from);
            let any = i64::from(random.u16() as i16);
            let pass = random.one_of(&[-2, -1, 0, 1, 2, passes - 1, passes, any]);
            pass * model.loop_ms() + edge + random.below(3) as i64 - 1
        }
        4 => model.total_ms() + random.below(5) as i64 - 2,
        5 => i64::from(random.u16() as i16),
        _ => return random.u32() as i32,
    };
    playhead.clamp(i32::MIN.into(), i32::MAX.into()) as i32
}

/// Whether every channel of `color` is between those of `a` and `b`, or at one of them.
fn is_between(color: Color, a: Color, b: Color) -> bool {
    let (a, b) = (channels(a), channels(b));
    channels(color)
        .into_iter()
        .enumerate()
        .all(|(i, level)| (a[i].min(b[i])..=a[i].max(b[i])).contains(&level))
}

fn check_playhead(
    random: &mut Random,
    model: &Model,
    sequence: &SequenceBuf<CAPACITY>,
    playhead: i32,
) {
    let sample = sequence.at(playhead);
    // From here on in 64 bits, with nothing to compare where that is no longer a playhead.
    let playhead = i64::from(playhead);
    let at = |playhead: i64| Some(sequence.at(i32::try_from(playhead).ok()?));

    match model.at(playhead) {
        Expected::Exactly(expected) => assert_eq!(sample, expected, "at {playhead}"),
        Expected::Fading {
            from,
            to,
            has_just_begun,
            left_ms,
        } => {
            assert_eq!(sample.hold, Hold::Changing, "at {playhead}");
            assert!(
                is_between(sample.color, from, to),
                "{:?} is not between {from:?} and {to:?}, at {playhead}",
                sample.color
            );
            if has_just_begun {
                assert_eq!(sample.color, from, "at {playhead}, where a fade begins");
            }

            let later_ms = 1 + random.u32() % left_ms;
            if later_ms < left_ms {
                if let Some(later) = at(playhead + i64::from(later_ms)) {
                    assert!(
                        is_between(later.color, sample.color, to),
                        "the fade at {playhead} has gone backwards {later_ms} ms later"
                    );
                }
            }
        }
    }

    match sample.hold {
        Hold::Changing => {}
        // One millisecond before the end finds a hold that is too long, and one after the start
        // a hold that does not count down.
        Hold::For(ms) => {
            for later_ms in [1, ms.get() - 1, random.u32() % ms] {
                if later_ms == 0 || later_ms == ms.get() {
                    continue;
                }
                if let Some(later) = at(playhead + i64::from(later_ms)) {
                    let expected = Sample {
                        color: sample.color,
                        hold: Hold::for_ms(ms.get() - later_ms),
                    };
                    assert_eq!(later, expected, "{later_ms} ms after {playhead}");
                }
            }
        }
        Hold::Forever => {
            let any = i64::from(random.u32() % 1_000_000);
            for later in [playhead + 1, playhead + any, i32::MAX.into()] {
                if let Some(later_sample) = at(later) {
                    assert_eq!(
                        later_sample, sample,
                        "at {later}, and at {playhead} forever"
                    );
                }
            }
        }
    }

    // A whole loop away an endless sequence is the same, and so is a finite one from its second
    // pass to its last.
    let loop_ms = model.loop_ms();
    let repeats_itself =
        |playhead| model.repeats.is_none() || (loop_ms..model.total_ms()).contains(&playhead);
    for other in [playhead - loop_ms, playhead + loop_ms] {
        if repeats_itself(playhead) && repeats_itself(other) {
            if let Some(other_sample) = at(other) {
                assert_eq!(other_sample, sample, "at {other}, a loop from {playhead}");
            }
        }
    }
}

/// Names the seed if a check fails, or if the library itself panics.
struct Seed(u64);

impl Drop for Seed {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("replay with STRIP_SEQUENCER_FUZZ_SEED={}", self.0);
        }
    }
}

/// Checks the sequence and the playheads that a seed stands for, and returns whether the
/// sequence could be built.
fn check(seed: Seed) -> bool {
    let mut random = Random::new(seed.0);
    let (builder, model) = draw_calls(&mut random);

    let result = builder.build();
    assert_eq!(result.as_ref().err(), model.broken_rule().as_ref());
    let Ok(sequence) = result else {
        return false;
    };

    for _ in 0..PLAYHEADS_PER_SEED {
        let playhead = draw_playhead(&mut random, &model);
        check_playhead(&mut random, &model, &sequence, playhead);
    }
    true
}

fn number_from_env(name: &str) -> Option<u64> {
    let text = env::var(name).ok()?;
    Some(text.parse().expect(name))
}

#[test]
fn any_sequence_follows_the_rules_and_shows_what_it_describes() {
    if let Some(seed) = number_from_env("STRIP_SEQUENCER_FUZZ_SEED") {
        check(Seed(seed));
        return;
    }

    let seeds = number_from_env("STRIP_SEQUENCER_FUZZ_ITERATIONS").unwrap_or(20_000);
    let built = (0..seeds).filter(|&seed| check(Seed(seed))).count() as u64;

    // A generator that made nothing but invalid sequences would pass every check above.
    assert!(built * 3 >= seeds, "only {built} of {seeds} could be built");
}
