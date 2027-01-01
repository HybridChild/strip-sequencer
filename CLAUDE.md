# CLAUDE.md

**strip-sequencer** is a `no_std` Rust library that turns the description of an animation and the time into the pixels of an addressable LED strip, and says when they next change.

## Where Things Are Explained

Each fact has one home. Correct it there rather than restating it elsewhere, this file included.

| Source | Holds | Read it before |
|--------|-------|----------------|
| [README.md](README.md) | What the crate is for | |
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
