//! A fire on the whole strip, drawn from the time alone. The user button changes its colors.

#![no_std]
#![no_main]

mod fire;

use defmt::info;
use embassy_executor::Spawner;
use embassy_time::{Duration, with_timeout};
use strip_sequencer::{Hold, Segment, Sequencer, Strip};
use strip_sequencer_nucleo_h753zi::{Board, CHANNELS, PIXELS, millis};

/// The place of the sequencer in its array.
const MAIN: usize = 0;

/// Brighter than the other examples, because most of a fire is a dull glow that would be black at
/// theirs. For the same reason it does not take more from a USB port.
const BRIGHTNESS: u8 = 129;

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let mut board = Board::init();

    let mut pixels = [[0; CHANNELS]; PIXELS];
    let mut seqs = [Sequencer::new()];
    let mut strip: Strip<PIXELS> = Strip::new();

    strip.set_brightness(BRIGHTNESS);
    strip
        .add(Segment::new(0..PIXELS, MAIN).color_fn(fire::burn))
        .unwrap();
    // With nothing loaded, the playhead counts the milliseconds from here.
    seqs[MAIN].play(millis());

    loop {
        let hold = strip.render(&mut pixels, &seqs, millis());
        board.leds.write(&pixels).await.unwrap();

        // Sleep until the picture changes or the button is pressed.
        let press = board.button.pressed();
        let pressed = match hold {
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
            info!("{}", fire::next_palette());
        }
    }
}
