//! The fire, which needs nothing but the library.
//!
//! The usual LED fire keeps a heat for every pixel, and moves it upward frame by frame. This one
//! stores nothing: [`burn()`] works out the heat of a pixel from its height and the time. The heat
//! is made of three things:
//!
//! - **The flame** rises and falls with noise, from a slow draught to a fast flicker.
//! - **Turbulence** runs up through it faster than it grows, so tongues tear off the top.
//! - **Embers** leave the tip at random moments, and cool as they climb.
//!
//! Pixel 0 is the base. Heights, levels and heats run from 0 to 65536, which is the whole strip or
//! full, so the fire fills a strip of any length.

use core::sync::atomic::{AtomicUsize, Ordering};

use strip_sequencer::{Color, Hold, Sample, Transition, hash, lerp};

/// The place in [`PALETTES`] of the colors that the fire has now.
///
/// It is a `static` because a `ColorFn` captures nothing. A change shows in the next frame, and
/// the flame keeps its shape, because that depends only on the time.
static PALETTE: AtomicUsize = AtomicUsize::new(0);

/// Gives the fire its next colors, and returns their name.
pub fn next_palette() -> &'static str {
    let next = (PALETTE.load(Ordering::Relaxed) + 1) % PALETTES.len();
    PALETTE.store(next, Ordering::Relaxed);
    PALETTES[next].name
}

/// Draws one pixel of the fire. It is a `ColorFn`, for a sequencer with nothing loaded and a
/// segment without a pixel delay, so the playhead is a time that is never negative.
pub fn burn(playhead_ms: i32, index: u16, count: u16) -> Sample {
    let t = playhead_ms as u32;
    let y = (2 * u32::from(index) + 1) * 32768 / u32::from(count); // the middle of the pixel
    let heat = flame_heat(y, t).max(ember_heat(y, t, count));
    let palette = &PALETTES[PALETTE.load(Ordering::Relaxed)];
    Sample {
        color: palette.color(heat),
        hold: Hold::Changing,
    }
}

/// Spreads numbers that follow each other, such as the cells of the noise, before they are hashed.
const SCATTER: u32 = 2_654_435_761;

/// Noise over a plane: a random level at every whole `x` and `y`, and an eased blend between them.
///
/// A whole step is 65536. The plane repeats after 65536 steps without a seam, so a coordinate may
/// overflow, and time can drive one for as long as it likes.
fn noise(x: u32, y: u32, seed: u32) -> u16 {
    let level = |x: u32, y: u32| (hash(x.wrapping_mul(SCATTER) ^ hash(y ^ seed)) >> 16) as u16;
    // Never blend linearly: the eye catches the corner at every whole step.
    let ease = |t: u32| Transition::EaseInOut.ease(t as u16);

    let (x0, y0) = (x >> 16, y >> 16);
    let (x1, y1) = ((x0 + 1) & 0xFFFF, (y0 + 1) & 0xFFFF);
    lerp(
        lerp(level(x0, y0), level(x1, y0), ease(x)),
        lerp(level(x0, y1), level(x1, y1), ease(x)),
        ease(y),
    )
}

/// Noise in time alone, with a new level every `period_ms`.
fn wobble(t: u32, period_ms: u32, seed: u32) -> u16 {
    noise(t.wrapping_mul(65536 / period_ms), 0, seed)
}

/// The height of the flame. The slow noise weighs the most, so it mostly breathes and sometimes
/// leaps.
fn flame_height(t: u32) -> u32 {
    let level = (3 * u32::from(wobble(t, 2600, 11))
        + 3 * u32::from(wobble(t, 800, 12))
        + 2 * u32::from(wobble(t, 300, 13))
        + u32::from(wobble(t, 110, 14)))
        / 9;
    let height = 38000 + (level as i32 - 32768) * 40000 / 32768;
    height.max(9000) as u32
}

/// Noise that is carried upward, and changes as it goes.
struct Turbulence {
    /// The size of a feature, in thousandths of the strip.
    size: u32,
    /// How far it climbs in a millisecond, in the steps of the noise.
    climb: u32,
    /// How much it changes in a millisecond, in the steps of the noise.
    churn: u32,
    seed: u32,
}

impl Turbulence {
    /// `rise` is in thousandths of the strip per second, and `life_ms` is how long a feature keeps
    /// its shape.
    const fn new(size: u32, rise: u32, life_ms: u32, seed: u32) -> Self {
        Self {
            size,
            climb: 65536 * rise / (1000 * size),
            churn: 65536 / life_ms,
            seed,
        }
    }

    fn at(&self, y: u32, t: u32) -> u32 {
        let x = t
            .wrapping_mul(self.climb)
            .wrapping_sub(y * 1000 / self.size);
        noise(x, t.wrapping_mul(self.churn), self.seed).into()
    }
}

const COARSE: Turbulence = Turbulence::new(300, 1400, 240, 21);
const FINE: Turbulence = Turbulence::new(130, 1900, 100, 22);

/// The heat of the flame at a height: full at the base, and nothing above its edge.
fn flame_heat(y: u32, t: u32) -> u16 {
    let turbulence = (2 * COARSE.at(y, t) + FINE.at(y, t)) / 3;
    let edge = flame_height(t) as i32 + (turbulence as i32 - 32768) * 16000 / 32768;
    if edge <= y as i32 {
        return 0;
    }
    let body = 65535 - y * 65535 / edge as u32;
    // The turbulence takes up to a fifth at the base, where the fire is steady, and up to four
    // fifths at the top, where it is ragged.
    let bite = 13000 + y * 39000 / 65536;
    let keep = 65535 - bite * (65535 - turbulence) / 65535;
    (body * keep / 65535) as u16
}

/// Time is cut into slots of this length, and an ember can leave the flame in each.
const EMBER_SLOT_MS: u32 = 280;

/// How many slots are searched for embers that still burn.
const EMBER_SLOTS: u32 = 5;

const EMBER_SHORTEST_MS: u32 = 450;
const EMBER_LONGEST_MS: u32 = 950;

const _: () = assert!(
    EMBER_LONGEST_MS <= (EMBER_SLOTS - 1) * EMBER_SLOT_MS,
    "an ember must be out before its slot is no longer searched"
);

/// The heat of the hottest ember at a height.
///
/// The hash of a slot says everything about its ember, so that none has to be remembered.
fn ember_heat(y: u32, t: u32, count: u16) -> u16 {
    let pixel = 65536 / u32::from(count);
    let newest = t / EMBER_SLOT_MS;
    let heat = |slot: u32| {
        let random = hash(slot.wrapping_mul(SCATTER) ^ 0x5EED);
        if random & 1 == 1 {
            return None; // No ember in half of the slots.
        }
        let birth = slot * EMBER_SLOT_MS + random % EMBER_SLOT_MS;
        let age = t.checked_sub(birth)?;
        let life = EMBER_SHORTEST_MS + (random >> 1) % (EMBER_LONGEST_MS - EMBER_SHORTEST_MS);
        let left = life.checked_sub(age)?;

        // It starts from the tip of the flame as it was then.
        let speed = 40 + (random >> 12) % 40;
        let height = flame_height(birth) + speed * age;
        // Between two pixels, both show a part of it.
        let share = pixel.checked_sub(height.abs_diff(y))? * 65535 / pixel;

        let cooling = 52000 * left / life;
        let flicker = 40000 + u32::from(wobble(t, 45, slot)) * 25535 / 65535;
        Some(cooling * flicker / 65535 * share / 65535)
    };
    let slots = newest.saturating_sub(EMBER_SLOTS - 1)..=newest;
    slots.filter_map(heat).max().unwrap_or(0) as u16
}

/// The colors of a fire, from cold to hot, one for each of [`HEATS`].
struct Palette {
    name: &'static str,
    colors: [Color; HEATS.len()],
}

/// The heats that have a color of their own. Between two of them, the colors are blended.
const HEATS: [u16; 6] = [0, 9800, 24900, 39300, 52400, 65535];

impl Palette {
    fn color(&self, heat: u16) -> Color {
        let above = HEATS
            .iter()
            .position(|&stop| heat < stop)
            .unwrap_or(HEATS.len() - 1);
        let below = above - 1;
        let into = u32::from(heat - HEATS[below]);
        let width = u32::from(HEATS[above] - HEATS[below]);
        Color::lerp(
            self.colors[below],
            self.colors[above],
            (into * 65535 / width) as u16,
        )
    }
}

/// The white LED joins in only where the fire is hottest. A strip without one leaves it out.
///
/// The colors look equally bright from one fire to the next, which was set by eye.
static PALETTES: [Palette; 6] = [
    Palette {
        name: "wood: red to yellow",
        colors: [
            Color::BLACK,
            Color::rgb(19137, 0, 0),
            Color::rgb(47842, 5980, 0),
            Color::rgb(60998, 25117, 0),
            Color::rgb(60998, 40665, 2392),
            Color::rgbw(60998, 48400, 9308, 33508),
        ],
    },
    Palette {
        name: "lithium: red to pink",
        colors: [
            Color::BLACK,
            Color::rgb(19135, 0, 0),
            Color::rgb(47901, 0, 5724),
            Color::rgb(62348, 0, 24549),
            Color::rgb(64475, 2246, 41103),
            Color::rgbw(65535, 8887, 49725, 33506),
        ],
    },
    Palette {
        name: "barium: green to yellow",
        colors: [
            Color::BLACK,
            Color::rgb(0, 15309, 0),
            Color::rgb(7475, 38273, 0),
            Color::rgb(31396, 48798, 0),
            Color::rgb(50831, 48798, 2392),
            Color::rgbw(60500, 48798, 9308, 33508),
        ],
    },
    Palette {
        name: "copper: green to cyan",
        colors: [
            Color::BLACK,
            Color::rgb(0, 15309, 0),
            Color::rgb(0, 38323, 5724),
            Color::rgb(0, 49881, 24550),
            Color::rgb(2808, 51583, 41105),
            Color::rgbw(11112, 52430, 49727, 33508),
        ],
    },
    Palette {
        name: "potassium: blue to magenta",
        colors: [
            Color::BLACK,
            Color::rgb(0, 0, 17223),
            Color::rgb(7475, 0, 43057),
            Color::rgb(31397, 0, 54899),
            Color::rgb(50832, 2126, 54899),
            Color::rgbw(60501, 8273, 54899, 33508),
        ],
    },
    Palette {
        name: "gas: blue to cyan",
        colors: [
            Color::BLACK,
            Color::rgb(0, 0, 17223),
            Color::rgb(0, 8038, 42875),
            Color::rgb(0, 31752, 51409),
            Color::rgb(2301, 47534, 47534),
            Color::rgbw(8679, 54837, 46073, 33508),
        ],
    },
];
