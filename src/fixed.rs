//! Integer arithmetic for the divisions a Cortex-M has no instruction for, and for places in a
//! loop.

use core::num::NonZeroU32;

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

/// Returns where `n` falls in a loop from 0 to `d − 1`.
///
/// Never write `n % d`: with a sign it is negative for every `n` below 0, and that is where a
/// pixel that lags looks.
pub(crate) fn wrap(n: i32, d: NonZeroU32) -> u32 {
    place_in_loop(n.unsigned_abs() % d, n < 0, d)
}

/// Does what [`wrap()`] does for a 64-bit `n`, and takes a `d` of at most 2^31.
pub(crate) fn wrap_64(n: i64, d: NonZeroU32) -> u32 {
    place_in_loop(remainder_64(n.unsigned_abs(), d), n < 0, d)
}

/// Returns the place in a loop of a number whose distance from 0 leaves `remainder`, which is
/// counted back from `d` for a number below 0.
fn place_in_loop(remainder: u32, below_0: bool, d: NonZeroU32) -> u32 {
    if below_0 && remainder != 0 {
        d.get() - remainder
    } else {
        remainder
    }
}

/// Returns `n % d`, for a `d` of at most 2^31.
///
/// Never write the remainder itself: in 64 bits it is a library call on every Cortex-M. This is
/// long division in base 2. A 32-bit remainder reduces the high word, and then the bits of the
/// low word are brought down one at a time, each doubling what is left over. That stays below
/// `d`, so doubling it and adding a bit fits a `u32`. It takes the same time for every `n`, so a
/// frame never costs more because the device has been running for long.
///
/// Never bring down several bits at a time with a `%` for each group: a Cortex-M0 has no divide
/// instruction, so each of them is a library call.
fn remainder_64(n: u64, d: NonZeroU32) -> u32 {
    let low = n as u32;
    let mut remainder = (n >> 32) as u32 % d;
    for bit in (0..32).rev() {
        remainder = (remainder << 1) | ((low >> bit) & 1);
        if remainder >= d.get() {
            remainder -= d.get();
        }
    }
    remainder
}
