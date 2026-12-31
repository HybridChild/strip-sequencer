//! Calls every entry point of the library, so that `analyze.sh` can check what they link.

#![no_std]
#![no_main]

use core::fmt::Write;
use core::hint::black_box;
use core::panic::PanicInfo;

use strip_sequencer::{
    Color, Hold, Sequence, SequenceBuf, SequenceBuilder, SequenceError, Sequencer, Transition, lerp,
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
        sequencers();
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

fn sequencers() {
    let mut borrowing = Sequencer::new();
    borrowing.load(black_box(&BLINK));
    play(&mut borrowing);

    let mut owning = Sequencer::<SequenceBuf<4>>::with_storage();
    if let Ok(sequence) = built_at_run_time() {
        owning.load_owned(sequence);
    }
    play(&mut owning);
}

fn play<S: AsRef<Sequence>>(seq: &mut Sequencer<S>) {
    black_box(&mut *seq).play(black_box(1));
    black_box(&mut *seq).pause(black_box(2));
    black_box(&mut *seq).seek(black_box(3));
    black_box(&mut *seq).play(black_box(4));
    let seq: &Sequencer<S> = black_box(seq);
    black_box(seq.is_playing());
    black_box(seq.playhead(black_box(5)));
    black_box(seq.sample(black_box(6)));
}

/// Something to display an error on.
struct Discard;

impl Write for Discard {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        black_box(text);
        Ok(())
    }
}
