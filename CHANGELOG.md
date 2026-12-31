# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `Color`, with 16 bits for each of red, green, blue and white. `Color::rgb()`, `rgbw()`, `rgb8()` and `hsv()` make one, and `Color::lerp()` blends two.
- `lerp()`, which blends two levels as `Color::lerp()` blends the channels of a color.
- `SequenceBuilder`, which makes a sequence of fades and holds, endless or repeated a number of times. In a `static`, `build_const()` turns a broken rule into a compile error that names it, and at run time `build()` returns it as a `SequenceError`.
- `Sequence` and `SequenceBuf`, the description of an animation. `Sequence::at()` returns a `Sample`: the color at a place on the timeline, and a `Hold` that says how long it stays.
- `Sequencer`, which plays a sequence. `load()` borrows one that is a `static`, and `load_owned()` takes over one that was built at run time. `play()`, `pause()` and `seek()` control its playhead, and `sample()` returns the color there and how long it stays.
- `Transition`, the curve of a fade. `ease()` applies it to a value of your own.
