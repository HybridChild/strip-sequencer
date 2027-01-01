//! The measurement that both chips run. Each crate sets up its clock and calls [`run`].

use core::hint::black_box;
use core::panic::PanicInfo;

use cortex_m::{asm, peripheral::SYST, peripheral::syst::SystClkSource};
use cortex_m_semihosting::debug;
use rtt_target::{rprint, rprintln};
use strip_sequencer::{
    Color, Hold, Segment, Sequence, SequenceBuf, SequenceBuilder, Sequencer, Strip, Transition,
};

const PIXELS: usize = 60;

static BLINK: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RED, 500)
    .hold(Color::BLACK, 500)
    .build_const();

static FADE: SequenceBuf<2> = SequenceBuilder::new()
    .fade_to(Color::RED, 1000, Transition::Linear)
    .fade_to(Color::BLUE, 1000, Transition::Linear)
    .build_const();

static COMET: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RGB_WHITE, 50)
    .fade_to(Color::BLACK, 450, Transition::Linear)
    .build_const();

static RAINBOW: SequenceBuf<6> = SequenceBuilder::new()
    .fade_to(Color::hsv(0x2AAA, 255, 255), 500, Transition::Linear)
    .fade_to(Color::hsv(0x5555, 255, 255), 500, Transition::Linear)
    .fade_to(Color::hsv(0x8000, 255, 255), 500, Transition::Linear)
    .fade_to(Color::hsv(0xAAAA, 255, 255), 500, Transition::Linear)
    .fade_to(Color::hsv(0xD555, 255, 255), 500, Transition::Linear)
    .fade_to(Color::hsv(0x0000, 255, 255), 500, Transition::Linear)
    .build_const();

static LONGEST: SequenceBuf<8> = SequenceBuilder::new()
    .fade_to(Color::hsv(0x0000, 255, 255), 100, Transition::EaseInOut)
    .fade_to(Color::hsv(0x1FFF, 255, 255), 100, Transition::EaseInOut)
    .fade_to(Color::hsv(0x3FFE, 255, 255), 100, Transition::EaseInOut)
    .fade_to(Color::hsv(0x5FFD, 255, 255), 100, Transition::EaseInOut)
    .fade_to(Color::hsv(0x7FFC, 255, 255), 100, Transition::EaseInOut)
    .fade_to(Color::hsv(0x9FFB, 255, 255), 100, Transition::EaseInOut)
    .fade_to(Color::hsv(0xBFFA, 255, 255), 100, Transition::EaseInOut)
    .fade_to(Color::hsv(0xDFF9, 255, 255), 100, Transition::EaseInOut)
    .build_const();

/// One row of the report.
struct Scenario {
    name: &'static str,
    /// The sequences that play, each with the segment that shows it, from the bottom up.
    layers: &'static [(&'static Sequence, Segment)],
    /// The moment that is drawn, in milliseconds after the sequences started.
    at_ms: u64,
    /// What `render()` has to return, which shows that the row measures what its name says.
    hold: Hold,
}

const FIRST: Segment = Segment::new(0..PIXELS, 0);
const SECOND: Segment = Segment::new(0..PIXELS, 1);

static SCENARIOS: [Scenario; 6] = [
    Scenario {
        name: "Hold",
        layers: &[(&BLINK, FIRST)],
        at_ms: 250,
        hold: Hold::for_ms(250),
    },
    Scenario {
        name: "Fade",
        layers: &[(&FADE, FIRST)],
        at_ms: 500,
        hold: Hold::Changing,
    },
    Scenario {
        name: "Comet",
        layers: &[(&COMET, FIRST.pixel_delay_ms(16))],
        at_ms: 300,
        hold: Hold::Changing,
    },
    Scenario {
        name: "Rainbow",
        layers: &[(&RAINBOW, FIRST.spread_ms(3000))],
        at_ms: 1234,
        hold: Hold::Changing,
    },
    Scenario {
        name: "Longest",
        layers: &[(&LONGEST, FIRST)],
        at_ms: 750,
        hold: Hold::Changing,
    },
    Scenario {
        name: "Overlay",
        layers: &[
            (&RAINBOW, FIRST.spread_ms(3000)),
            (&COMET, SECOND.pixel_delay_ms(16)),
        ],
        at_ms: 1234,
        hold: Hold::Changing,
    },
];

/// Frames that are not measured, which bring the code into the flash cache.
const WARMUP_FRAMES: u32 = 10;
const FRAMES: u32 = 100;

/// When the sequences start, on the clock of the benchmark.
const START_MS: u64 = 1000;

/// SysTick counts down over 24 bits.
const SYSTICK_MAX: u32 = 0x00FF_FFFF;

/// Measures every scenario and prints the table of the report.
pub fn run(mut syst: SYST, cpu_hz: u32) -> ! {
    syst.set_clock_source(SystClkSource::Core);
    syst.set_reload(SYSTICK_MAX);
    syst.clear_current();
    syst.enable_counter();

    let overhead = (0..WARMUP_FRAMES).map(|_| cycles(|| ()).0).min().unwrap();
    let mhz = cpu_hz / 1_000_000;

    rprintln!("| Scenario | RGB, cycles | RGB, µs | RGBW, cycles | RGBW, µs |");
    rprintln!("|----------|------------:|--------:|-------------:|---------:|");
    for scenario in &SCENARIOS {
        rprint!("| {} |", scenario.name);
        for taken in [
            measure::<3>(scenario, overhead),
            measure::<4>(scenario, overhead),
        ] {
            rprint!(" {} | {:.1} |", taken, taken as f32 / mhz as f32);
        }
        rprintln!();
    }

    exit(debug::EXIT_SUCCESS)
}

/// The cycles of one frame in pixels of `C` bytes, on average.
fn measure<const C: usize>(scenario: &Scenario, overhead: u32) -> u32 {
    let mut pixels = [[0; C]; PIXELS];
    let mut seqs = [Sequencer::new(), Sequencer::new()];
    let mut strip = Strip::new();
    for (seq, &(sequence, segment)) in seqs.iter_mut().zip(scenario.layers) {
        seq.load(sequence);
        seq.play(START_MS);
        strip.add(segment).unwrap();
    }

    let mut total = 0;
    for frame in 0..WARMUP_FRAMES + FRAMES {
        let now = START_MS + scenario.at_ms;
        let (taken, hold) = cycles(|| render(&strip, &mut pixels, &seqs, now));
        assert_eq!(hold, scenario.hold, "{}", scenario.name);

        if frame >= WARMUP_FRAMES {
            total += taken - overhead;
        }
    }
    (total + FRAMES / 2) / FRAMES
}

/// Kept out of line, so that every scenario runs the same code and pays for the call.
#[inline(never)]
fn render<const C: usize>(
    strip: &Strip<PIXELS>,
    pixels: &mut [[u8; C]; PIXELS],
    seqs: &[Sequencer],
    now: u64,
) -> Hold {
    strip.render(pixels, seqs, now)
}

/// The cycles that `f` takes, plus those of reading the counter.
#[inline(always)]
fn cycles<T>(f: impl FnOnce() -> T) -> (u32, T) {
    // The barriers and `black_box` keep the compiler from moving work into or out of the measurement.
    asm::dmb();
    let start = SYST::get_current();
    asm::dmb();
    let result = black_box(f());
    asm::dmb();
    let end = SYST::get_current();
    (start.wrapping_sub(end) & SYSTICK_MAX, result)
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    rprintln!("{}", info);
    exit(debug::EXIT_FAILURE)
}

/// Ends `probe-rs run` with this status.
fn exit(status: debug::ExitStatus) -> ! {
    loop {
        debug::exit(status);
    }
}
