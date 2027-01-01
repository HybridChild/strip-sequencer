//! Calls every entry point of the library, so that `analyze.sh` can check what they link.

#![no_std]
#![no_main]

use core::fmt::Write;
use core::hint::black_box;
use core::panic::PanicInfo;

use strip_sequencer::{
    Color, Hold, Sample, Segment, Sequence, SequenceBuf, SequenceBuilder, SequenceError, Sequencer,
    Strip, Transition, hash, lerp,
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
        strips();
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

// `generate_report.sh` reads the sizes of the types from the symbols of these.
#[used]
static SEQUENCE: SequenceBuf<1> = SequenceBuilder::new().hold(Color::RED, 1).build_const();
#[used]
static SEQUENCER: Sequencer = Sequencer::new();
#[used]
static OWNING_SEQUENCER: Sequencer<SequenceBuf<2>> = Sequencer::with_storage();
#[used]
static SEGMENT: Segment = Segment::new(0..1, 0);
#[used]
static STRIP: Strip<30> = Strip::new();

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

fn strips() {
    let mut strip: Strip<30> = black_box(Strip::new());
    let segment = Segment::new(black_box(0..30), black_box(0));
    for segment in [
        segment.pixel_delay_ms(black_box(1)),
        segment.spread_ms(black_box(2)),
        segment.color_fn(black_box(scattered)),
    ] {
        if let Err(error) = black_box(&mut strip).add(black_box(segment)) {
            let _ = write!(Discard, "{error}");
        }
    }
    black_box(&mut strip).remove(black_box(1));
    black_box(&mut strip).set_brightness(black_box(2));

    show(&strip, &[Sequencer::new(), Sequencer::new()]);
    show(&strip, &[Sequencer::<SequenceBuf<4>>::with_storage()]);
    black_box(&mut strip).remove_all();
}

fn show<S: AsRef<Sequence>>(strip: &Strip<30>, seqs: &[Sequencer<S>]) {
    black_box(black_box(strip).finished(black_box(0), black_box(seqs), black_box(1)));
    let mut rgb = [[0; 3]; 30];
    black_box(black_box(strip).render(black_box(&mut rgb), black_box(seqs), black_box(2)));
    let mut rgbw = [[0; 4]; 30];
    black_box(black_box(strip).render(black_box(&mut rgbw), black_box(seqs), black_box(3)));
}

fn scattered(playhead_ms: i32, index: u16, _count: u16) -> Sample {
    BLINK.at(playhead_ms.wrapping_sub((hash(index.into()) >> 22) as i32))
}

/// Something to display an error on.
struct Discard;

impl Write for Discard {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        black_box(text);
        Ok(())
    }
}
