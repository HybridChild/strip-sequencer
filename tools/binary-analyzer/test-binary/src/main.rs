//! Calls every entry point of the library, so that `analyze.sh` can check what they link.

#![no_std]
#![no_main]

use core::hint::black_box;
use core::panic::PanicInfo;

use strip_sequencer::{Color, lerp};

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    loop {
        colors();
    }
}

fn colors() {
    let a = Color::rgb(black_box(1), black_box(2), black_box(3));
    let b = Color::rgbw(black_box(1), black_box(2), black_box(3), black_box(4));
    black_box(Color::lerp(black_box(a), black_box(b), black_box(5)));
    black_box(Color::rgb8(black_box(1), black_box(2), black_box(3)));
    black_box(Color::hsv(black_box(1), black_box(2), black_box(3)));
    black_box(lerp(black_box(1), black_box(2), black_box(3)));
}
