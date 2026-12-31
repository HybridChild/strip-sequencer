//! Integer arithmetic for the divisions a Cortex-M has no instruction for.

/// Returns `x / 65535`, rounded down, for an `x` of at most 65535².
///
/// Never write the division itself: on a Cortex-M0 it is a library call, for every channel of
/// every fading pixel. 65535 is 2^16 − 1, so `x / 65535` is `x / 2^16` times
/// 1 + 2^−16 + 2^−32 + …, and the first correction with a carry of one is enough. It is exact
/// up to 65535², the largest product of two 16-bit numbers, and there the sum still fits a
/// `u32`.
pub(crate) const fn div_65535(x: u32) -> u32 {
    (x + 1 + (x >> 16)) >> 16
}
