# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `Color`, with 16 bits for each of red, green, blue and white. `Color::rgb()`, `rgbw()`, `rgb8()` and `hsv()` make one, and `Color::lerp()` blends two.
- `lerp()`, which blends two levels as `Color::lerp()` blends the channels of a color.
