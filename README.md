# strip-sequencer

A `no_std` Rust library that animates addressable LED strips, such as the WS2812 and the SK6812, on microcontrollers.

[![Platform](https://img.shields.io/badge/platform-no__std-blue)](https://github.com/HybridChild/strip-sequencer)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-green)](https://github.com/HybridChild/strip-sequencer)

## Overview

You describe an animation once, as a list of colors and how long each takes. **strip-sequencer** works out what every pixel shows at any moment, writes it into an array you own, and tells you how long until it changes. Your driver sends the array to the strip.

- **One mechanism makes the common effects.** Every pixel shows the same animation, and each can lag the one before it by a fixed time. Depending on the colors and the lag, that is a blink, a comet, a rainbow, a wipe or a progress bar. For anything else, [a function of yours](docs/FEATURES.md#drawing-with-a-function) picks the colors.
- **It never drifts.** Colors are looked up from the time itself, so a frame that comes late shows what belongs there now, and animations that start together stay together.
- **The device can sleep.** `render()` returns how long the picture stays as it is, so the device knows whether to draw again at its frame rate, after *n* ms, or not until your code changes something.
- **Animations can overlap.** Lay an alert over a background, and when the alert goes, the background is where it would have been without it.
- **A mistake in an animation is a compile error** that names the mistake. One built from user input returns an error instead. Once an animation is built, nothing that plays or draws it can fail.
- **Strips with a white LED in every pixel work too.** Draw into pixels of four bytes instead of three, and [set the white](docs/FEATURES.md#the-white-channel) like any other channel.

The crate uses no heap, no floating point and no `unsafe`, and has no required dependencies. It touches no hardware and reads no clock, so it works with any HAL, and an animation can be tested on a laptop. [DESIGN.md](docs/DESIGN.md#non-goals) says what is left out and why. For single LEDs there is [rgb-sequencer](https://github.com/HybridChild/rgb-sequencer).

## Quick Start

```toml
[dependencies]
strip-sequencer = "0.1"
```

It needs Rust 1.85 or later.

Here the whole strip blinks red. The sequence `BLINK` describes the animation, the `Sequencer` plays it, the `Segment` says which pixels show it, and the `Strip` draws them into the array:

```rust
use strip_sequencer::{Color, Hold, Segment, SequenceBuf, SequenceBuilder, Sequencer, Strip};

const PIXELS: usize = 30;

// The place of the sequencer in its array.
const MAIN: usize = 0;

// Red for 500 ms and dark for 500 ms, over and over. Checked by the compiler, stored in flash.
static BLINK: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RED, 500)
    .hold(Color::BLACK, 500)
    .build_const();

fn main() -> ! {
    let mut pixels = [[0; 3]; PIXELS];              // red, green and blue for each pixel
    let mut seqs = [Sequencer::new()];
    let mut strip: Strip<PIXELS> = Strip::new();

    seqs[MAIN].load(&BLINK);
    seqs[MAIN].play(millis());                      // your clock, as a u64 of milliseconds
    strip.add(Segment::new(0..PIXELS, MAIN)).unwrap();

    loop {
        let hold = strip.render(&mut pixels, &seqs, millis());
        write_to_strip(&pixels);                    // your driver, in the byte order of the chip

        match hold {
            Hold::Changing => sleep_ms(16),         // a fade: about 60 frames a second
            Hold::For(ms) => sleep_ms(ms.get()),
            Hold::Forever => wait_for_event(),      // nothing changes until your code changes it
        }
    }
}
```

`millis()`, `write_to_strip()`, `sleep_ms()` and `wait_for_event()` stand for your platform's own, and the guide says how to [read the clock](docs/FEATURES.md#the-clock) and [send the pixels](docs/FEATURES.md#sending-the-pixels). The same program for a real board is the [`blink`](examples/nucleo-h753zi/src/bin/blink.rs) example.

After a call that changes something, such as `play()` or `add()`, render again at once, because the last hold did not take the change into account. A loop that sleeps therefore needs a way to be woken.

Give the segment a [pixel delay](docs/FEATURES.md#segments-and-the-pixel-delay), and the same red travels down the strip. The other common effects are among the [recipes](docs/FEATURES.md#recipes).

## Footprint and Speed

| | Size |
|-|-----:|
| Code and constants in flash, Cortex-M0+ | 3.3 KB |
| Code and constants in flash, Cortex-M4F | 3.0 KB |
| A sequence of two steps, in flash | 64 B |
| `Sequencer`, in RAM | 24 B |
| `Strip` with room for four segments, in RAM | 72 B |
| The pixels, in RAM | 3 or 4 B each |

The flash is that of a whole main loop that uses most of the crate, from the [binary report](reports/binary_report.md). It includes up to 1 KB of the compiler's own routines, which many programs link already. Building a sequence at run time adds 0.3 KB. Nothing but the pixels grows with the length of the strip.

| Drawing 60 pixels | One animation | Two on top of each other |
|-|-----:|-----:|
| RP2040, Cortex-M0+ at 125 MHz | 0.16 to 0.25 ms | 0.41 ms |
| RP2350, Cortex-M33 at 150 MHz | 0.08 to 0.13 ms | 0.21 ms |

Sending them to a WS2812 takes 1.8 ms. The RP2040 divides in hardware. On a Cortex-M0 that cannot, such as an STM32F0, an animation that fades takes about half as many cycles again.

The times are for RGB pixels and code optimized for size, and the reports for the [RP2040](reports/rp2040_benchmarks.md) and the [RP2350](reports/rp2350_benchmarks.md) have the cycles of each animation, also for RGBW and for code optimized for speed.

## Documentation

- **[FEATURES.md](docs/FEATURES.md)** - Every feature with examples, then recipes for the common effects
- **[DESIGN.md](docs/DESIGN.md)** - How the crate works, and the reasons behind the design
- **[API reference](https://docs.rs/strip-sequencer)** - Every public type and method on docs.rs
- **[examples/](examples/README.md)** - Programs for a NUCLEO-H753ZI with Embassy: a blink, the recipes and a fire

[StripSequencer](https://github.com/HybridChild/StripSequencer) is the same mechanism as a C++20 library.

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.

## Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
