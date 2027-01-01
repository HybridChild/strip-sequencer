//! The smallest complete application: the whole strip blinks red. Start one of your own from it.

#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_time::Timer;
use strip_sequencer::{Color, Hold, Segment, SequenceBuf, SequenceBuilder, Sequencer, Strip};
use strip_sequencer_nucleo_h753zi::{BRIGHTNESS, Board, CHANNELS, PIXELS, millis};

static BLINK: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RED, 500)
    .hold(Color::BLACK, 500)
    .build_const();

/// The place of the sequencer in its array.
const MAIN: usize = 0;

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let mut board = Board::init();

    let mut pixels = [[0; CHANNELS]; PIXELS];
    let mut seqs = [Sequencer::new()];
    let mut strip: Strip<PIXELS> = Strip::new();

    strip.set_brightness(BRIGHTNESS);
    strip.add(Segment::new(0..PIXELS, MAIN)).unwrap();
    seqs[MAIN].load(&BLINK);
    seqs[MAIN].play(millis());

    loop {
        let hold = strip.render(&mut pixels, &seqs, millis());
        board.leds.write(&pixels).await.unwrap();

        // Sleep until the picture changes.
        match hold {
            Hold::Changing => Timer::after_millis(16).await, // a fade, at about 60 frames a second
            Hold::For(ms) => Timer::after_millis(ms.get().into()).await,
            Hold::Forever => core::future::pending().await,
        }
    }
}
