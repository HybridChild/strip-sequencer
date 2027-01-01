//! Board support for the NUCLEO-H753ZI and the strip on it, shared by the examples.

#![no_std]

use defmt_rtt as _;
use panic_probe as _;

mod ws2812;

use embassy_stm32::exti::{self, ExtiInput};
use embassy_stm32::gpio::Pull;
use embassy_stm32::mode::Async;
use embassy_stm32::{bind_interrupts, dma, interrupt, peripherals};
use embassy_time::{Duration, Instant, Timer};

pub use ws2812::Ws2812;

/// The number of pixels on the strip.
pub const PIXELS: usize = 11;

/// The bytes of a pixel: 4 on a strip with a white LED in every pixel, and 3 on any other.
pub const CHANNELS: usize = 4;

/// A brightness that a USB port can supply, about 5% of the light.
///
/// It leaves a channel 12 levels from dark to full, so a fade of a second or more moves in visible
/// steps.
pub const BRIGHTNESS: u8 = 74;

bind_interrupts!(struct Irqs {
    DMA1_STREAM0 => dma::InterruptHandler<peripherals::DMA1_CH0>;
    EXTI15_10 => exti::InterruptHandler<interrupt::typelevel::EXTI15_10>;
});

/// The parts of the board that the examples use.
pub struct Board {
    /// The strip, with its data line on PD5 (Arduino D53).
    pub leds: Ws2812<PIXELS, CHANNELS>,
    /// The blue user button on PC13.
    pub button: Button,
}

impl Board {
    /// Sets up the pins and starts the clock behind [`millis()`].
    pub fn init() -> Self {
        let p = embassy_stm32::init(Default::default());
        Self {
            leds: Ws2812::new(p.USART2, p.PD5, p.DMA1_CH0, Irqs).unwrap(),
            button: Button {
                pin: ExtiInput::new(p.PC13, p.EXTI13, Pull::None, Irqs),
                is_down: false,
                settled: Instant::MIN,
            },
        }
    }
}

/// A button that pulls its pin high while it is pressed.
pub struct Button {
    pin: ExtiInput<'static, Async>,
    is_down: bool,
    /// When the contacts are done bouncing after the last change.
    settled: Instant,
}

impl Button {
    /// Waits for the next press.
    ///
    /// The future can be dropped at any time, as a timeout does, and no press is lost: one that
    /// began in the meantime ends the next wait at once.
    pub async fn pressed(&mut self) {
        loop {
            Timer::at(self.settled).await;
            // These wait for a level. An edge could pass between two calls.
            if self.is_down {
                self.pin.wait_for_low().await;
            } else {
                self.pin.wait_for_high().await;
            }
            self.is_down = !self.is_down;
            self.settled = Instant::now() + Duration::from_millis(30);
            if self.is_down {
                return;
            }
        }
    }
}

/// Milliseconds since boot.
pub fn millis() -> u64 {
    Instant::now().as_millis()
}
