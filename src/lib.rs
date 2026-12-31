#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! Turns the description of an animation and the time into the pixels of an addressable LED
//! strip, such as a WS2812 or an SK6812.
//!
//! The [feature guide](https://github.com/HybridChild/strip-sequencer/blob/main/docs/FEATURES.md)
//! shows how to use it, and the
//! [design document](https://github.com/HybridChild/strip-sequencer/blob/main/docs/DESIGN.md)
//! gives the reasons behind it.

mod builder;
mod color;
mod fixed;
mod sample;
mod segment;
mod sequence;
mod sequencer;
mod strip;
mod transition;

pub use builder::{SequenceBuilder, SequenceError};
pub use color::{Color, lerp};
pub use sample::{Hold, Sample};
pub use segment::{ColorFn, Segment, hash};
pub use sequence::{Sequence, SequenceBuf};
pub use sequencer::{NoStorage, Sequencer};
pub use strip::{Strip, StripFull};
pub use transition::Transition;
