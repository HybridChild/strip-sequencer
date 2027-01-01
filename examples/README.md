# Examples

Three programs for a NUCLEO-H753ZI with a strip of 11 SK6812 RGBW pixels, in one crate that runs on [Embassy](https://embassy.dev). Each draws a frame, sends it and sleeps until the picture changes.

| Program | Shows |
|---------|-------|
| [`blink`](nucleo-h753zi/src/bin/blink.rs) | The smallest complete application, to start one of your own from |
| [`showcase`](nucleo-h753zi/src/bin/showcase.rs) | The [recipes](../docs/FEATURES.md#recipes) of the guide, one for each press of the blue user button |
| [`flame`](nucleo-h753zi/src/bin/flame/main.rs) | A fire drawn by a [function](../docs/FEATURES.md#drawing-with-a-function) from the time alone. The button steps through six sets of colors, which the function reads from a `static`. |

## Running One

Connect the data input of the strip to PD5, which is D53 on connector CN9, and the strip's supply to 5 V and GND. The brightness is low enough to power it from the USB port.

```bash
cargo install probe-rs-tools --locked         # once
rustup target add thumbv7em-none-eabihf       # once
cd nucleo-h753zi
cargo run --release --bin blink
```

`showcase` and `flame` log the name of what they show.

## Using Another Strip or Board

[`src/lib.rs`](nucleo-h753zi/src/lib.rs) sets up the board, and everything that depends on the strip is there:

- `PIXELS` is the length of the strip.
- `CHANNELS` is 4 for a strip with a white LED in every pixel, and 3 for any other, such as a WS2812B.
- `BRIGHTNESS` can go up to 255 if the strip has a supply of its own. `flame` sets its own brightness.

For another STM32, change the pins there, the chip in `Cargo.toml` and in `.cargo/config.toml`, and the target if it has another core.

Embassy has no driver for these strips on an STM32, so the crate brings one. [`src/ws2812.rs`](nucleo-h753zi/src/ws2812.rs) needs nothing but Embassy and a UART that can invert its output, and you can copy it into an application of your own.
