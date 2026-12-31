//! Calls every entry point of the library, so that `analyze.sh` can check what they link.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use strip_sequencer as _;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    loop {
        core::hint::spin_loop();
    }
}
