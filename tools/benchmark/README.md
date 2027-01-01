# benchmark

Measures the CPU cycles that one `render()` of a strip of 60 pixels takes on a Raspberry Pi Pico (RP2040, Cortex-M0+) and a Pico 2 (RP2350, Cortex-M33). It needs no strip, because sending the pixels is up to the driver.

Connect the board through a debug probe that [probe-rs](https://probe.rs) supports, such as the Raspberry Pi Debug Probe. The benchmark replaces the program on the board.

```bash
cargo install probe-rs-tools --locked                            # once
rustup target add thumbv6m-none-eabi thumbv8m.main-none-eabihf   # once
./run_benchmark.sh rp2040
./run_benchmark.sh rp2350
```

The script runs the benchmark optimized for speed and for size, and writes the tables to `reports/rp2040_benchmarks.md` or `reports/rp2350_benchmarks.md`.

## The Scenarios

| Scenario | What every pixel does |
|----------|-----------------------|
| Hold | Shows a hold, with nothing to blend. This is the least a frame can cost. |
| Fade | Blends in one linear fade, all pixels at the same point. |
| Comet | Shows a comet with a pixel delay of 16 ms. At the moment drawn, 53 pixels fade and 7 hold. |
| Rainbow | Blends in one of six linear fades that are spread across the strip. |
| Longest | Blends in the last of eight eased fades, so the lookup passes seven steps to find it. |
| Overlay | Is drawn twice: the rainbow, and a comet over it. |

They are those of [StripSequencer](https://github.com/HybridChild/StripSequencer)'s `frame_cost`, so the two libraries can be compared.

## What Is Measured

`harness.rs` draws the same moment of each scenario 100 times, and reads the cycle counter of the core before and after each call. The cycles include calling `render()` and returning from it, but not reading the counter. Each call has to return the hold that belongs to its scenario. If one does not, the benchmark stops and the report stays as it was.

**The code runs from the flash cache.** The first frames are not counted, and `measured.x` keeps the code and the tables of a frame next to each other, so that they do not evict each other. In an application, a frame takes longer when other code has used the cache since the last one.

**The RP2040 divides in hardware.** Its HAL uses the divider of the chip, and most pixels take one or two divisions. A Cortex-M0 without one, such as an STM32F0, does them in software, so the report of the RP2040 has a table for that as well.
