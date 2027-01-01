# CLAUDE.md

**strip-sequencer** is a `no_std` Rust library that turns the description of an animation and the time into the pixels of an addressable LED strip, and says when they next change.

## Where Things Are Explained

Each fact has one home. Correct it there rather than restating it elsewhere, this file included.

| Source | Holds | Read it before |
|--------|-------|----------------|
| [README.md](README.md) | What the crate is for, one complete example, headline numbers | |
| [docs/FEATURES.md](docs/FEATURES.md) | How the API is used, with recipes | writing example or user-facing code |
| [docs/DESIGN.md](docs/DESIGN.md) | The mechanism, the priorities, the non-goals, and the decisions with their prices | changing behavior, or assessing the crate |
| rustdoc | The contract of a single declaration, and the reason behind it | changing that declaration |
| [tools/binary-analyzer/README.md](tools/binary-analyzer/README.md) | What the library must never link, and how that is checked | adding a public function |
| [tools/benchmark/README.md](tools/benchmark/README.md) | How the cycles of a frame are measured | changing the pixel loop |
| [examples/README.md](examples/README.md) | The programs for a real strip, and how to run them | changing an example |
| [reports/](reports/) | What the crate costs in flash, RAM and cycles, written by the two tools | quoting a number |
| [CHANGELOG.md](CHANGELOG.md) | User-visible changes, under `[Unreleased]` until a release | finishing a user-visible change |

## Invariants of `src/`

DESIGN.md gives the reason for each.

- `no_std` with no heap and no `unsafe` (`#![forbid(unsafe_code)]`). The only dependency is the optional `defmt` feature, which derives `defmt::Format`. No cargo feature changes what the crate does.
- A frame depends on the segments, their sequencers and the time, and on nothing else. The crate keeps no state for a pixel, so its own data does not grow with the strip.
- The library reads no clock and touches no hardware. `now` is a `u64` of milliseconds passed in, durations are `u32` milliseconds and playheads and delays are `i32` milliseconds, with names in `_ms`.
- Clock arithmetic wraps. No value of `now` can make a call panic.
- The rules of a sequence are checked when it is built, and never again. Only `build_const()` can panic in a release build, and nothing in the frame loop can fail.
- The hold can end too early, but never too late.
- Integer arithmetic only, also at compile time. Never divide in 64 bits or by 65535: the first is a library call on every Cortex-M, and the second on a Cortex-M0.
- A channel has 16 bits until it is written to a pixel. Brightness comes first, then gamma, then the cut to 8 bits.
- Every color has a white channel. Pixels of four bytes receive it, and pixels of three leave it out.
- The frames are those of StripSequencer, byte for byte. A change to the arithmetic, to gamma or to `Color::hsv()` has to be made in both.
- `Sequencer`, `Strip` and `SequenceBuilder` have neither `Copy`, `Clone` nor `Default`.

## Writing Code Against the API

FEATURES.md is the reference. The mistakes most easily made:

- After a control call, such as `play()`, `add()` or `set_brightness()`, render again at once. The last hold did not know about the call.
- A steady color is loaded and never played. If it plays, the device wakes at the end of every step to draw the same thing.
- A `ColorFn` whose color may still change returns `Hold::Changing`, or the time until it does. `Hold::Forever` means never again, and the strip handles a sequencer that stands still by itself.
- The `index` a `ColorFn` gets counts from the start of its segment, not of the strip.
- A `ColorFn` that draws from the time alone needs a sequencer with nothing loaded, such as a new one. With a sequence loaded, the playhead starts over at the end of its loop.
- `u64::from()` on a 32-bit tick compiles, and every animation jumps when the tick wraps. Extend it, as FEATURES.md does in "The clock".
- `Color::rgb()` takes levels up to 65535, so `Color::rgb(255, 0, 0)` is too dim to see. `Color::rgb8()` takes levels up to 255.
- A pixel holds red, green, blue and white, in that order. The order of the chip is up to the driver.
- `build_const()` belongs in a `static` or a `const`. Anywhere else a broken rule is a panic, so call `build()`.
- A segment that is removed and added again goes on top, so add its overlays again after it.
- A low brightness leaves few levels. Dim colors are black, and a slow fade moves in visible steps.

## Testing

- Tests are in `tests/`, one file per area, and use the public interface only. `src/` holds no `#[cfg(test)]`.
- A test's name is a sentence about what the user sees, and it covers something no other test does. New behavior needs tests.
- `tests/docs.rs` compiles and runs the `rust` blocks of README.md and FEATURES.md, with the tests in `tests/docs/harness.rs`. If a recipe turns awkward, that is a finding about the interface, so raise it and do not hide it in the harness.
- The hash of each recipe comes from StripSequencer. Never replace one with the hash that a failure prints.
- What must not compile is a `compile_fail` doctest on the item that refuses it. Such a test passes on any error, so test the message at run time as well, or read it in the output of the compiler if it comes from a `const` block.
- The binary analyzer sees only what `tools/binary-analyzer/test-binary/src/main.rs` calls, so call every new public function there.

## Commands

`scripts/ci-local` runs what CI runs, and `scripts/ci-local clippy test` only the steps it names. Run it before committing.

```bash
cargo test
STRIP_SEQUENCER_FUZZ_SEED=42 cargo test --test fuzz_tests    # replays the seed that a failure names
tools/binary-analyzer/generate_report.sh                     # measures flash and RAM into reports/
tools/benchmark/run_benchmark.sh rp2040                      # or rp2350: measures cycles on a connected board into reports/
```

The examples under `examples/` and the tools under `tools/` are separate crates.

The pixel loop has unusual forms that were measured, with the reason beside each. Run the benchmark before and after changing it. README.md and DESIGN.md quote numbers from `reports/`, so update them when a report changes.

Write each markdown paragraph as one line and let editors soft-wrap it.

## Terminology

Use these words in code, comments, tests and documents. Spelling is American.

- "sequence" for the description of an animation, made of "steps"; a step is a "fade" or a "hold"
- "endless" for a sequence that repeats forever, "finite" for one with a repeat count
- "start color" and "landing color" for what a finite sequence shows before its start and after its end
- "playhead" for the place on the timeline of a sequence that shows now; a "sequencer" supplies it, and "plays" or "stands still"
- "segment" for a run of pixels that shows a sequencer
- "pixel delay" for how far each pixel "lags" the one before it, "stagger" for the lag across the segment
- "the hold" for what `render()` returns: how long the picture stays as it is
- "control call" for `play()`, `pause()`, `seek()` and the others that change what shows
- "finished" for a segment whose sequencer is playing a finite sequence and whose pixels have all landed
- "background" for a segment, "overlay" for one added after it that covers it
- "pixels" for the array the application owns and `render()` draws into
- "strip-sequencer" for the project, "StripSequencer" for the C++ library with the same mechanism
