# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2027-01-01

The first release.

### Added

- `Color`, with 16 bits for each of red, green, blue and white. `Color::rgb()`, `rgbw()`, `rgb8()` and `hsv()` make one, and `Color::lerp()` blends two.
- `lerp()`, which blends two levels as `Color::lerp()` blends the channels of a color.
- `SequenceBuilder`, which makes a sequence of fades and holds, endless or repeated a number of times. In a `static`, `build_const()` turns a broken rule into a compile error that names it, and at run time `build()` returns it as a `SequenceError`.
- `Sequence` and `SequenceBuf`, the description of an animation. `Sequence::at()` returns a `Sample`: the color at a place on the timeline, and a `Hold` that says how long it stays.
- `Sequencer`, which plays a sequence. `load()` borrows one that is a `static`, and `load_owned()` takes over one that was built at run time. `play()`, `pause()` and `seek()` control its playhead, and `sample()` returns the color there and how long it stays.
- `Segment`, a run of pixels that shows a sequencer. `pixel_delay_ms()` and `spread_ms()` let each pixel lag the one before it, so an animation travels, and `color_fn()` draws with a `ColorFn` of your own in place of the sequence.
- `Strip`, which holds the segments. `render()` draws them into an array of pixels, with white or without, and returns how long the picture stays as it is. `finished()` says when a finite sequence has landed on every pixel, `set_brightness()` dims the strip evenly to the eye, and `add()` returns `StripFull` when there is no room for another segment.
- `hash()`, which gives a `ColorFn` numbers that look random and are the same in every frame.
- `Transition`, the curve of a fade. `ease()` applies it to a value of your own.
- A `defmt` feature, with which everything the crate returns can be logged.
- Examples for a NUCLEO-H753ZI on Embassy, with a driver that sends the pixels to a WS2812 or SK6812 strip from a UART.

[Unreleased]: https://github.com/HybridChild/strip-sequencer/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/HybridChild/strip-sequencer/releases/tag/v0.1.0
