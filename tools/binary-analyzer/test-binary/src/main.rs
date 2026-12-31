//! Calls every entry point of the library, so that `analyze.sh` can check what they link.

#![no_std]
#![no_main]

use core::fmt::Write;
use core::hint::black_box;
use core::panic::PanicInfo;

use strip_sequencer::{
    Color, Hold, Sequence, SequenceBuf, SequenceBuilder, SequenceError, Transition, lerp,
};

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    loop {
        colors();
        sequences();
    }
}

fn colors() {
    let a = Color::rgb(black_box(1), black_box(2), black_box(3));
    let b = Color::rgbw(black_box(1), black_box(2), black_box(3), black_box(4));
    black_box(Color::lerp(black_box(a), black_box(b), black_box(5)));
    black_box(Color::rgb8(black_box(1), black_box(2), black_box(3)));
    black_box(Color::hsv(black_box(1), black_box(2), black_box(3)));
    black_box(lerp(black_box(1), black_box(2), black_box(3)));
}

static BLINK: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RED, 500)
    .hold(Color::BLACK, 500)
    .build_const();

fn sequences() {
    let sequence: &Sequence = &BLINK;
    black_box(black_box(sequence).at(black_box(1)));

    match built_at_run_time() {
        Ok(sequence) => {
            black_box(black_box(&sequence).at(black_box(1)));
            let sequence: &Sequence = black_box(&sequence).as_ref();
            black_box(sequence);
        }
        Err(error) => {
            let _ = write!(Discard, "{error}");
        }
    }

    black_box(black_box(Transition::EaseInOut).ease(black_box(1)));
    black_box(Hold::for_ms(black_box(1)).min(black_box(Hold::Forever)));
}

fn built_at_run_time() -> Result<SequenceBuf<4>, SequenceError> {
    let mut builder = SequenceBuilder::new()
        .start_color(black_box(Color::RED))
        .landing_color(black_box(Color::BLUE))
        .hold(black_box(Color::GREEN), black_box(1));
    for _ in 0..black_box(3) {
        builder = builder.fade_to(
            black_box(Color::BLACK),
            black_box(1),
            black_box(Transition::Linear),
        );
    }
    builder.repeat(black_box(1)).build()
}

/// Something to display an error on.
struct Discard;

impl Write for Discard {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        black_box(text);
        Ok(())
    }
}
