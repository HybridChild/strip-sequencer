//! The main loop of an application, from which `generate_report.sh` measures the flash the library
//! takes.

#![no_std]
#![no_main]

use core::hint::black_box;
use core::panic::PanicInfo;

use strip_sequencer::{
    Color, Hold, Sample, Segment, SequenceBuf, SequenceBuilder, Sequencer, Strip, Transition, hash,
};

const PIXELS: usize = 30;

static COMET: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RGB_WHITE, 50)
    .fade_to(Color::BLACK, 450, Transition::Linear)
    .build_const();

static ALERT: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RED, 100)
    .hold(Color::BLACK, 100)
    .repeat(3)
    .build_const();

const MAIN: usize = 0;
const OVER: usize = 1;

#[cfg(not(feature = "run_time"))]
type Storage = strip_sequencer::NoStorage;
#[cfg(feature = "run_time")]
type Storage = SequenceBuf<2>;

struct App {
    strip: Strip<PIXELS>,
    seqs: [Sequencer<Storage>; 2],
}

/// What the application is told to do, which the compiler cannot see through.
struct Input {
    command: u8,
    value: u8,
    now: u64,
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let mut app = App {
        strip: Strip::new(),
        seqs: [Sequencer::with_storage(), Sequencer::with_storage()],
    };
    let mut pixels = [[0; 3]; PIXELS];
    loop {
        let input = black_box(Input {
            command: 0,
            value: 0,
            now: 0,
        });
        let hold = frame(black_box(&mut app), black_box(&mut pixels), &input);
        black_box(hold);
    }
}

#[inline(never)]
fn frame(app: &mut App, pixels: &mut [[u8; 3]; PIXELS], input: &Input) -> Hold {
    let App { strip, seqs } = app;
    let now = input.now;
    let whole = Segment::new(0..PIXELS, MAIN);

    match input.command {
        0 => {
            seqs[MAIN].load(&COMET);
            seqs[MAIN].play(now);
            strip.remove_all();
            let _ = strip.add(whole.pixel_delay_ms(16));
        }
        1 => {
            seqs[OVER].load(&ALERT);
            seqs[OVER].play(now);
            let _ = strip.add(Segment::new(0..PIXELS, OVER));
        }
        2 => {
            strip.remove(MAIN);
            let _ = strip.add(whole.color_fn(twinkle));
        }
        3 => seqs[MAIN].pause(now),
        4 => seqs[MAIN].seek(input.value.into()),
        5 => strip.set_brightness(input.value),
        #[cfg(feature = "run_time")]
        6 => {
            let breathe = SequenceBuilder::new()
                .fade_to(Color::hsv(0, 255, input.value), 1000, Transition::EaseInOut)
                .fade_to(Color::BLACK, 1000, Transition::EaseInOut)
                .build();
            if let Ok(sequence) = breathe {
                seqs[MAIN].load_owned(sequence);
                seqs[MAIN].play(now);
            }
        }
        _ => {}
    }

    if strip.finished(OVER, seqs, now) {
        strip.remove(OVER);
    }
    strip.render(pixels, seqs, now)
}

/// Every pixel flashes at a moment of its own.
fn twinkle(playhead_ms: i32, index: u16, _count: u16) -> Sample {
    COMET.at(playhead_ms - (hash(index.into()) >> 22) as i32)
}
