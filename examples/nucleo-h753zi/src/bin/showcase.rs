//! Shows the recipes of the guide, one for each press of the user button.
//!
//! Some of them differ from the guide, to suit a strip of 11 pixels at a low brightness.

#![no_std]
#![no_main]

use defmt::info;
use embassy_executor::Spawner;
use embassy_time::{Duration, with_timeout};
use strip_sequencer::{
    Color, Hold, Sample, Segment, Sequence, SequenceBuf, SequenceBuilder, Sequencer, Strip,
    Transition, hash,
};
use strip_sequencer_nucleo_h753zi::{BRIGHTNESS, Board, CHANNELS, PIXELS, millis};

// The places of the sequencers in their array.
const MAIN: usize = 0;
const OTHER: usize = 1;
const ALERT: usize = 2;

/// Where the right half of the strip begins.
const MIDDLE: usize = PIXELS / 2;

/// What a recipe is drawn with.
struct Scene {
    /// They have room for a sequence built at run time, which the fade to a new color needs.
    seqs: [Sequencer<SequenceBuf<1>>; 3],
    strip: Strip<PIXELS>,
}

impl Scene {
    fn play(&mut self, sequencer: usize, sequence: &'static Sequence, now: u64) {
        self.seqs[sequencer].load(sequence);
        self.seqs[sequencer].play(now);
    }

    fn add(&mut self, segment: Segment) {
        self.strip.add(segment).unwrap();
    }
}

struct Recipe {
    name: &'static str,
    /// Puts it on a strip without segments.
    show: fn(&mut Scene, now: u64),
    /// Whether it shows the [value](value_after) and not the time.
    follows_value: bool,
}

impl Recipe {
    const fn new(name: &'static str, show: fn(&mut Scene, u64)) -> Self {
        Self {
            name,
            show,
            follows_value: false,
        }
    }

    const fn following_value(name: &'static str, show: fn(&mut Scene, u64)) -> Self {
        Self {
            name,
            show,
            follows_value: true,
        }
    }
}

static RECIPES: [Recipe; 14] = [
    Recipe::new("solid color", |scene, _| {
        scene.seqs[MAIN].load(&READY); // and never play it
        scene.add(Segment::new(0..PIXELS, MAIN));
    }),
    // From the blue of the solid color, because its sequence is still loaded.
    Recipe::new("fading to a new color", |scene, now| {
        show_status(&mut scene.seqs[MAIN], Color::GREEN, now);
        scene.add(Segment::new(0..PIXELS, MAIN));
    }),
    Recipe::new("blink", |scene, now| {
        scene.play(MAIN, &BLINK, now);
        scene.add(Segment::new(0..PIXELS, MAIN));
    }),
    Recipe::new("breathe", |scene, now| {
        scene.play(MAIN, &BREATHE, now);
        scene.add(Segment::new(0..PIXELS, MAIN));
    }),
    Recipe::new("comet", |scene, now| {
        scene.play(MAIN, &COMET, now);
        scene.add(Segment::new(0..PIXELS, MAIN).pixel_delay_ms(24));
    }),
    Recipe::new("rainbow", |scene, now| {
        scene.play(MAIN, &RAINBOW, now);
        scene.add(Segment::new(0..PIXELS, MAIN).spread_ms(3000));
    }),
    Recipe::new("static gradient", |scene, _| {
        scene.seqs[MAIN].load(&RAINBOW); // and never play it
        scene.add(Segment::new(0..PIXELS, MAIN).spread_ms(3000));
    }),
    Recipe::new("wipe", |scene, now| {
        scene.play(MAIN, &WIPE, now);
        scene.add(Segment::new(0..PIXELS, MAIN).pixel_delay_ms(30));
    }),
    Recipe::following_value("progress bar", |scene, _| {
        scene.seqs[MAIN].load(&PROGRESS);
        scene.add(Segment::new(0..PIXELS, MAIN).pixel_delay_ms(MS_PER_PIXEL));
    }),
    Recipe::following_value("meter", |scene, _| {
        scene.seqs[MAIN] = Sequencer::with_storage();
        scene.add(
            Segment::new(0..PIXELS, MAIN)
                .pixel_delay_ms(MS_PER_PIXEL)
                .color_fn(meter),
        );
    }),
    Recipe::new("twinkle", |scene, now| {
        // With a sequence loaded, the playhead would start over at the end of it.
        scene.seqs[MAIN] = Sequencer::with_storage();
        scene.seqs[MAIN].play(now);
        scene.add(Segment::new(0..PIXELS, MAIN).color_fn(twinkle));
    }),
    Recipe::new("two animations side by side", |scene, now| {
        scene.play(MAIN, &BLINK, now);
        scene.play(OTHER, &COMET, now);
        scene.add(Segment::new(0..MIDDLE, MAIN));
        scene.add(Segment::new(MIDDLE..PIXELS, OTHER).pixel_delay_ms(40));
    }),
    Recipe::new("two halves converging", |scene, now| {
        scene.play(MAIN, &COMET, now);
        scene.add(Segment::new(0..MIDDLE, MAIN).pixel_delay_ms(40));
        scene.add(Segment::new(MIDDLE..PIXELS, MAIN).pixel_delay_ms(-40));
    }),
    Recipe::new("alert over a background", |scene, now| {
        scene.play(MAIN, &CALM, now);
        scene.add(Segment::new(0..PIXELS, MAIN));
        // Only on the middle of the strip, so the background shows on both sides of it.
        scene.play(ALERT, &ALARM, now);
        scene.add(Segment::new(PIXELS / 4..PIXELS - PIXELS / 4, ALERT));
    }),
];

static READY: SequenceBuf<1> = SequenceBuilder::new().hold(Color::BLUE, 1000).build_const();

/// Fades from the color that shows now, so a status light never jumps.
fn show_status(seq: &mut Sequencer<SequenceBuf<1>>, color: Color, now: u64) {
    let fade = SequenceBuilder::new()
        .start_color(seq.sample(now).color)
        .fade_to(color, 300, Transition::Linear)
        .repeat(1)
        .build();
    if let Ok(fade) = fade {
        seq.load_owned(fade);
        seq.play(now);
    }
}

static BLINK: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RED, 500)
    .hold(Color::BLACK, 500)
    .build_const();

static BREATHE: SequenceBuf<2> = SequenceBuilder::new()
    .fade_to(Color::RGB_WHITE, 1000, Transition::EaseInOut)
    .fade_to(Color::BLACK, 1000, Transition::EaseInOut)
    .build_const();

static COMET: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RGB_WHITE, 50)
    .fade_to(Color::BLACK, 450, Transition::Linear)
    .build_const();

static RAINBOW: SequenceBuf<6> = SequenceBuilder::new()
    .fade_to(Color::hsv(0x2AAA, 255, 255), 500, Transition::Linear) // red to yellow
    .fade_to(Color::hsv(0x5555, 255, 255), 500, Transition::Linear) // to green
    .fade_to(Color::hsv(0x8000, 255, 255), 500, Transition::Linear) // to cyan
    .fade_to(Color::hsv(0xAAAA, 255, 255), 500, Transition::Linear) // to blue
    .fade_to(Color::hsv(0xD555, 255, 255), 500, Transition::Linear) // to magenta
    .fade_to(Color::hsv(0x0000, 255, 255), 500, Transition::Linear) // and back to red
    .build_const();

static WIPE: SequenceBuf<1> = SequenceBuilder::new()
    .start_color(Color::BLACK)
    .fade_to(Color::GREEN, 200, Transition::Linear)
    .landing_color(Color::GREEN)
    .repeat(1)
    .build_const();

/// How much of the timeline each pixel of the progress bar and the meter has to itself.
const MS_PER_PIXEL: i32 = 10;

static PROGRESS: SequenceBuf<1> = SequenceBuilder::new()
    .start_color(Color::BLACK)
    .fade_to(Color::RED, MS_PER_PIXEL as u32, Transition::Linear)
    .landing_color(Color::RED)
    .repeat(1)
    .build_const();

/// Moves the progress bar or the meter.
fn set_progress(seq: &mut Sequencer<SequenceBuf<1>>, percent: u8) {
    seq.seek(i32::from(percent) * PIXELS as i32 * MS_PER_PIXEL / 100);
}

/// A progress bar that runs from green to red along the strip.
fn meter(playhead_ms: i32, index: u16, count: u16) -> Sample {
    let last = u32::from(count.max(2) - 1);
    let place = u32::from(index) * 65535 / last;
    let full = Color::lerp(Color::GREEN, Color::RED, place as u16);
    let lit = playhead_ms.clamp(0, MS_PER_PIXEL) * 65535 / MS_PER_PIXEL;
    Sample {
        color: Color::lerp(Color::BLACK, full, lit as u16),
        hold: Hold::Changing,
    }
}

/// How long a pixel has for each of its sparks, which is longer than a spark lasts.
const TURN_MS: i32 = 800;

/// Lets each pixel spark at a random moment of every turn, so no pattern repeats. On a short strip
/// that would be easy to see.
fn twinkle(playhead_ms: i32, index: u16, _count: u16) -> Sample {
    let level_from = |turn: i32| {
        let start_ms = hash(hash(index.into()) ^ turn as u32) % TURN_MS as u32;
        spark(playhead_ms - turn * TURN_MS - start_ms as i32)
    };
    // The spark of the last turn can still be fading.
    let turn = playhead_ms / TURN_MS;
    let level = level_from(turn).max(level_from(turn - 1));
    Sample {
        color: Color::rgb(level, level, level),
        hold: Hold::Changing,
    }
}

/// The level of a spark, by the time since it began.
///
/// It fades out quickly, because a low brightness turns a slow fade into visible steps.
fn spark(age_ms: i32) -> u16 {
    let level = match age_ms {
        0..80 => age_ms * 65535 / 80,
        80..480 => (480 - age_ms) * 65535 / 400,
        _ => 0,
    };
    level as u16
}

/// Never fades to black, which a low brightness turns into a long dark pause.
static CALM: SequenceBuf<2> = SequenceBuilder::new()
    .fade_to(Color::BLUE, 1500, Transition::EaseInOut)
    .fade_to(Color::rgb8(0, 0, 144), 1500, Transition::EaseInOut)
    .build_const();

static ALARM: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RED, 200)
    .hold(Color::BLACK, 200)
    .repeat(5)
    .build_const();

/// Stands for a value that an application gets from elsewhere, such as the progress of a download.
/// It goes from 0 to 100 percent in three seconds, and stays there.
fn value_after(ms: u64) -> u8 {
    (ms / 30).min(100) as u8
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let mut board = Board::init();
    let mut pixels = [[0; CHANNELS]; PIXELS];
    let mut scene = Scene {
        seqs: [const { Sequencer::with_storage() }; 3],
        strip: Strip::new(),
    };
    scene.strip.set_brightness(BRIGHTNESS);

    for recipe in RECIPES.iter().cycle() {
        info!("{}", recipe.name);
        let start = millis();
        scene.strip.remove_all();
        (recipe.show)(&mut scene, start);

        loop {
            let now = millis();
            if scene.strip.finished(ALERT, &scene.seqs, now) {
                scene.strip.remove(ALERT);
            }

            // The strip does not know when the value changes, so its hold is not enough.
            let mut value_hold = Hold::Forever;
            if recipe.follows_value {
                let percent = value_after(now - start);
                set_progress(&mut scene.seqs[MAIN], percent);
                if percent < 100 {
                    value_hold = Hold::Changing;
                }
            }

            let strip_hold = scene.strip.render(&mut pixels, &scene.seqs, now);
            board.leds.write(&pixels).await.unwrap();

            // Sleep until the picture changes or the button is pressed.
            let press = board.button.pressed();
            let pressed = match strip_hold.min(value_hold) {
                Hold::Changing => with_timeout(Duration::from_millis(16), press).await.is_ok(),
                Hold::For(ms) => with_timeout(Duration::from_millis(ms.get().into()), press)
                    .await
                    .is_ok(),
                Hold::Forever => {
                    press.await;
                    true
                }
            };
            if pressed {
                break;
            }
        }
    }
}
