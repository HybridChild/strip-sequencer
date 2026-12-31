use strip_sequencer::{Color, lerp};

/// Levels where a blend is most likely to go wrong: both ends of a channel, and either side of
/// a byte boundary.
const LEVELS: [u16; 12] = [
    0, 1, 254, 255, 256, 257, 12345, 32767, 32768, 65280, 65534, 65535,
];

/// The red, green, blue and white of a color. Its channels are private, so they are read from
/// its `Debug` output.
fn channels(color: Color) -> [u16; 4] {
    let text = format!("{color:?}");
    let mut numbers = text
        .split(|c: char| !c.is_ascii_digit())
        .filter(|number| !number.is_empty())
        .map(|number| number.parse().unwrap());
    let channels = std::array::from_fn(|_| numbers.next().unwrap());
    assert_eq!(numbers.next(), None, "{text} has more than four numbers");
    channels
}

#[test]
fn a_blend_starts_at_the_first_level_and_ends_at_the_second() {
    for a in LEVELS {
        for b in LEVELS {
            assert_eq!(lerp(a, b, 0), a, "from {a} to {b}");
            assert_eq!(lerp(a, b, 65535), b, "from {a} to {b}");
        }
    }
}

#[test]
fn a_blend_never_steps_backwards() {
    for a in LEVELS {
        for b in LEVELS {
            let mut previous = a;
            for t in 0..=65535 {
                let level = lerp(a, b, t);
                let backwards = if a <= b {
                    level < previous
                } else {
                    level > previous
                };
                assert!(!backwards, "from {a} to {b}, at {t}");
                previous = level;
            }
        }
    }
}

/// A blend is a sum divided by 65535. For `lerp(k, k, t)` the sum is `k * 65535`, and for
/// `lerp(k, k - 1, 1)` it is one less, so these are the two sides of every place where the
/// quotient steps. The division never decreases, so between them it cannot be wrong either.
#[test]
fn a_blend_is_exact_and_rounds_down() {
    assert_eq!(lerp(0, 0, 1), 0);
    for k in 1..=65535 {
        assert_eq!(lerp(k, k, 1), k);
        assert_eq!(lerp(k, k - 1, 1), k - 1);
    }
}

#[test]
fn a_blend_of_colors_blends_every_channel_on_its_own() {
    let a = Color::rgbw(0, 65535, 1000, 65535);
    let b = Color::rgbw(65535, 0, 1000, 0);

    assert_eq!(Color::lerp(a, b, 0), a);
    assert_eq!(
        Color::lerp(a, b, 32768),
        Color::rgbw(32768, 32767, 1000, 32767)
    );
    assert_eq!(Color::lerp(a, b, 65535), b);
}

#[test]
fn rgb8_spreads_a_byte_over_the_whole_channel() {
    for byte in 0..=255 {
        let level = u16::from(byte) * 257;
        assert_eq!(
            Color::rgb8(byte, byte, byte),
            Color::rgb(level, level, level)
        );
    }
    assert_eq!(
        Color::rgb8(255, 255, 255),
        Color::rgb(65535, 65535, 65535),
        "255 is full level"
    );
}

#[test]
fn a_color_without_a_white_level_leaves_the_white_led_dark() {
    assert_eq!(Color::rgb(1, 2, 3), Color::rgbw(1, 2, 3, 0));
    assert_eq!(Color::rgb8(1, 2, 3), Color::rgbw(257, 514, 771, 0));
    for hue in (0..=65535).step_by(7) {
        for saturation in [255, 0] {
            let [.., white] = channels(Color::hsv(hue, saturation, 255));
            assert_eq!(white, 0, "hue {hue}, saturation {saturation}");
        }
    }
}

#[test]
fn the_named_colors_are_at_full_level() {
    assert_eq!(Color::BLACK, Color::rgb(0, 0, 0));
    assert_eq!(Color::RED, Color::rgb(65535, 0, 0));
    assert_eq!(Color::GREEN, Color::rgb(0, 65535, 0));
    assert_eq!(Color::BLUE, Color::rgb(0, 0, 65535));
    assert_eq!(Color::RGB_WHITE, Color::rgb(65535, 65535, 65535));
}

/// Walks the whole wheel, also from 65535 back to 0. A jump between two of its six parts would
/// not show in a rainbow that stands still, but one that turns would flicker.
#[test]
fn turning_the_hue_never_makes_a_channel_jump() {
    // One step of the hue moves a channel by 6 of 65535 at most, and rounding adds 1.
    const LARGEST_STEP: u16 = 7;

    for saturation in [255, 128, 1] {
        for value in [255, 128, 1] {
            let mut previous = channels(Color::hsv(65535, saturation, value));
            for hue in 0..=65535 {
                let current = channels(Color::hsv(hue, saturation, value));
                for (now, before) in current.into_iter().zip(previous) {
                    assert!(
                        now.abs_diff(before) <= LARGEST_STEP,
                        "{before} to {now} at hsv({hue}, {saturation}, {value})"
                    );
                }
                previous = current;
            }
        }
    }
}

/// These two hues are the only ones that land exactly on the start of a sixth of the wheel.
#[test]
fn hue_0_is_red_and_half_a_turn_is_cyan() {
    assert_eq!(Color::hsv(0, 255, 255), Color::RED);
    assert_eq!(Color::hsv(0x8000, 255, 255), Color::rgb(0, 65535, 65535));
}

#[test]
fn a_hue_without_saturation_is_gray() {
    for hue in (0..=65535).step_by(7) {
        assert_eq!(Color::hsv(hue, 0, 255), Color::RGB_WHITE, "hue {hue}");
        assert_eq!(
            Color::hsv(hue, 0, 100),
            Color::rgb8(100, 100, 100),
            "hue {hue}"
        );
    }
}

#[test]
fn a_hue_without_value_is_black() {
    for hue in (0..=65535).step_by(7) {
        assert_eq!(Color::hsv(hue, 255, 0), Color::BLACK, "hue {hue}");
    }
}

#[test]
fn a_palette_can_be_worked_out_when_compiling() {
    const PALETTE: [Color; 3] = [
        Color::hsv(0x8000, 255, 255),
        Color::lerp(Color::BLACK, Color::RED, 65535),
        Color::rgbw(0, 0, 0, lerp(0, 65535, 32768)),
    ];

    assert_eq!(
        PALETTE,
        [
            Color::rgb(0, 65535, 65535),
            Color::RED,
            Color::rgbw(0, 0, 0, 32768)
        ]
    );
}
