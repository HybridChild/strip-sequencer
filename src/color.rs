//! Colors, the blend that every fade is made of, and the way from a color to the bytes of a pixel.

use crate::fixed::div_65535;

/// Returns the level between `a` at a `t` of 0 and `b` at 65535, rounded down.
///
/// This is what [`Color::lerp()`] does to each channel, for a function that blends something
/// other than a color, such as a height. It is exact at both ends, and never steps backwards
/// as `t` grows.
// Always inlined, because optimizing for size would make a call of it for every channel of every
// fading pixel, and the call is as long as the blend.
#[inline(always)]
pub const fn lerp(a: u16, b: u16, t: u16) -> u16 {
    // The weights add up to 65535, so the sum is at most 65535², which `div_65535()` can take.
    // Never write `a + (b - a) * t / 65535`: where `b` is below `a`, it needs a sign.
    div_65535(a as u32 * (65535 - t as u32) + b as u32 * t as u32) as u16
}

/// A color with 16 bits for each of red, green, blue and white.
///
/// The levels are even to the eye, so half of 65535 looks about half as bright. White is for
/// strips with a white LED in every pixel, and does not show on others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Color {
    r: u16,
    g: u16,
    b: u16,
    w: u16,
}

impl Color {
    /// Every LED off.
    pub const BLACK: Self = Self::rgb(0, 0, 0);

    /// Red at full level.
    pub const RED: Self = Self::rgb8(255, 0, 0);

    /// Green at full level.
    pub const GREEN: Self = Self::rgb8(0, 255, 0);

    /// Blue at full level.
    pub const BLUE: Self = Self::rgb8(0, 0, 255);

    // Never add a `WHITE` for the white LED: beside `RED` it would read as "the strip looks
    // white", and that LED is usually warmer and dimmer than the mix of the other three.
    /// White mixed from red, green and blue at full level, which works on every strip.
    ///
    /// The white LED alone is `Color::rgbw(0, 0, 0, 65535)`.
    pub const RGB_WHITE: Self = Self::rgb8(255, 255, 255);

    /// Creates a color from levels of 0 to 65535, with white at 0.
    ///
    /// Levels of 0 to 255 are too dim to see here. [`rgb8()`](Self::rgb8) takes those.
    pub const fn rgb(r: u16, g: u16, b: u16) -> Self {
        Self::rgbw(r, g, b, 0)
    }

    /// Creates a color from levels of 0 to 65535, with one for the white LED.
    pub const fn rgbw(r: u16, g: u16, b: u16, w: u16) -> Self {
        Self { r, g, b, w }
    }

    /// Creates a color from levels of 0 to 255, with white at 0.
    pub const fn rgb8(r: u8, g: u8, b: u8) -> Self {
        // Times 257 and not `<< 8`, which would make 255 into 65280 and never reach full level.
        Self::rgb(r as u16 * 257, g as u16 * 257, b as u16 * 257)
    }

    /// Creates a color from its place on the color wheel, with white at 0.
    ///
    /// The hue runs once around the wheel from 0 to 65535: red, yellow, green, cyan, blue,
    /// magenta and back to red. A saturation of 0 is gray and 255 the pure color, and a value
    /// of 0 is black and 255 full level.
    pub const fn hsv(hue: u16, saturation: u8, value: u8) -> Self {
        // The wheel has six parts. In each of them one channel stays at the top, one at the
        // base that the saturation leaves, and one moves between the two.
        let turned = hue as u32 * 6;
        let part = turned >> 16;
        // Always even, so it ends at 65534, and the channel that moves ends at most one level
        // short of where the next part begins.
        let position = turned & 0xFFFF;

        // Both products are at most 65535², which `div_65535()` can take. Dividing by 255 is
        // dividing by 65535 with the other factor times 257.
        let top = value as u32 * 257;
        let base = div_65535(top * ((255 - saturation as u32) * 257));
        let moved = div_65535((top - base) * position);

        let rising = (base + moved) as u16;
        let falling = (top - moved) as u16;
        let top = top as u16;
        let base = base as u16;

        match part {
            0 => Self::rgb(top, rising, base),  // red to yellow
            1 => Self::rgb(falling, top, base), // yellow to green
            2 => Self::rgb(base, top, rising),  // green to cyan
            3 => Self::rgb(base, falling, top), // cyan to blue
            4 => Self::rgb(rising, base, top),  // blue to magenta
            _ => Self::rgb(top, base, falling), // magenta to red
        }
    }

    /// Returns the color between `a` at a `t` of 0 and `b` at 65535, as a linear fade does.
    ///
    /// Every channel is blended on its own, white included, as [`lerp()`] does. Halfway looks
    /// halfway to the eye, and does not emit half the light.
    pub const fn lerp(a: Self, b: Self, t: u16) -> Self {
        Self::blend(&a, &b, t)
    }

    /// Does what [`lerp()`](Self::lerp) does, for the pixel loop.
    ///
    /// Never take the colors by value here: one is 8 bytes, so the compiler makes it a 64-bit
    /// number and shifts the channels out of that, which takes longer than to blend one of them.
    pub(crate) const fn blend(a: &Self, b: &Self, t: u16) -> Self {
        Self {
            r: lerp(a.r, b.r, t),
            g: lerp(a.g, b.g, t),
            b: lerp(a.b, b.b, t),
            w: lerp(a.w, b.w, t),
        }
    }

    /// Returns the bytes of a pixel that shows this color: red, green, blue and white, or as many
    /// of them as fit in `C`.
    pub(crate) fn to_bytes<const C: usize>(self, brightness: u8) -> [u8; C] {
        let mut bytes = [0; C];
        // Never leave out the `&`: an array that is iterated by value makes a function call for
        // every channel of every pixel when optimizing for size.
        for (byte, &channel) in bytes.iter_mut().zip(&[self.r, self.g, self.b, self.w]) {
            *byte = emitted(channel, brightness);
        }
        bytes
    }
}

/// Returns the light to emit for a channel, which is where its 16 bits become 8.
///
/// Brightness comes first, while the channel still has 16 bits, and then gamma. The other way
/// around, a brightness of 128 would halve the light, which looks far brighter than half.
fn emitted(channel: u16, brightness: u8) -> u8 {
    // The top byte of `channel * brightness / 255`, or one more. With 1 added to the brightness,
    // the division is a shift, and 255 still leaves every level as it is and 0 makes it black.
    let level = (u32::from(channel) * (u32::from(brightness) + 1)) >> 16;
    // The level is at most 255 already. The cast shows the compiler that it is inside the table,
    // so no panic is linked.
    GAMMA[usize::from(level as u8)]
}

/// The light that looks as bright as each level, which is `255 * (level / 255)^2.5` rounded to
/// the nearest.
static GAMMA: [u8; 256] = gamma_table();

/// Works out [`GAMMA`] without floating point, which an exponent of 2.5 allows, because `x^2.5` is
/// the square root of `x^5`.
///
/// The light is the largest `n` for which `n - 1/2` is at most the exact value. With both sides
/// doubled and squared, that is `(2n - 1)^2 * 255^3 <= 4 * level^5`.
///
/// Never call it outside a `static`: it counts in 64 bits.
const fn gamma_table() -> [u8; 256] {
    let mut table = [0; 256];
    let mut level = 0;
    while level < 256 {
        let limit = 4 * (level as u64).pow(5);
        let mut n: u64 = 0;
        while n < 255 && (2 * n + 1).pow(2) * 255_u64.pow(3) <= limit {
            n += 1;
        }
        table[level] = n as u8;
        level += 1;
    }
    table
}
