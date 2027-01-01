//! A driver for WS2812 and SK6812 strips, which sends the pixels from a UART with its output
//! inverted.
//!
//! It needs nothing but Embassy, so it can be copied into another application.

use embassy_stm32::interrupt::typelevel::Binding;
use embassy_stm32::mode::Async;
use embassy_stm32::usart::{Config, ConfigError, Error, Instance, TxDma, TxPin, UartTx};
use embassy_stm32::{Peri, dma};
use embassy_time::Timer;

/// Five bits of the UART make one bit of the strip, which lasts 1.56 µs.
///
/// This suits both chips: a zero is high for 312.5 ns and a one for 625 ns. Never raise it to
/// 4 Mbaud, where a one is too short for a WS2812B.
///
/// A UART reaches it from any clock of 24 MHz or more. Never move the driver to SPI because the
/// UART of another chip cannot invert its output, without checking the clock: SPI divides only by
/// powers of two, and many clocks then miss the timing.
const BAUDRATE: u32 = 3_200_000;

/// How long the line is low before a frame, which is what makes the strip take it as a new one.
///
/// A WS2812B needs 280 µs. The FIFO of the UART can hold another 53 µs of the last frame when the
/// DMA is done.
const RESET_US: u64 = 350;

/// A strip of `N` pixels, each of `C` bytes: 3 for red, green and blue, or 4 with white.
pub struct Ws2812<const N: usize, const C: usize> {
    uart: UartTx<'static, Async>,
    /// The frame as the UART sends it, with two bits of the strip in each byte.
    frame: [[[u8; 4]; C]; N],
}

impl<const N: usize, const C: usize> Ws2812<N, C> {
    /// Sets up the UART. The strip keeps what it shows until the first [`write()`](Self::write).
    pub fn new<T: Instance, D: TxDma<T>>(
        uart: Peri<'static, T>,
        tx: Peri<'static, impl TxPin<T>>,
        tx_dma: Peri<'static, D>,
        irq: impl Binding<D::Interrupt, dma::InterruptHandler<D>> + 'static,
    ) -> Result<Self, ConfigError> {
        let mut config = Config::default();
        config.baudrate = BAUDRATE;
        config.invert_tx = true;
        Ok(Self {
            uart: UartTx::new(uart, tx, tx_dma, irq, config)?,
            frame: [[[0; 4]; C]; N],
        })
    }

    /// Sends the pixels, given as red, green, blue and white.
    ///
    /// Never drop the future before it is done, as a timeout around it would: the strip then shows
    /// the part that was sent, over the rest of the last frame.
    pub async fn write(&mut self, pixels: &[[u8; C]; N]) -> Result<(), Error> {
        for (encoded, &pixel) in self.frame.iter_mut().zip(pixels) {
            let mut in_order = pixel;
            in_order.swap(0, 1); // The chip takes green first.
            *encoded = in_order.map(encode);
        }

        // Before the frame and not after it, which also clears a stray pulse from startup.
        Timer::after_micros(RESET_US).await;
        self.uart
            .write(self.frame.as_flattened().as_flattened())
            .await
    }
}

/// Encodes one byte of a pixel, which the strip takes from its highest bit.
///
/// The start and stop bits are part of the signal. With the output inverted, a byte on the UART is
/// ten bits that begin high and end low, and they carry two bits of the strip:
///
/// ```text
/// UART     start  0  1  2  3   4  5  6  7  stop
/// strip     high  a  -  -  -  high b -  -  low       a zero is 10000, a one is 11000
/// ```
///
/// The bits `a` and `b` are low in the byte where the line is to be high.
fn encode(byte: u8) -> [u8; 4] {
    [6, 4, 2, 0].map(|shift| {
        let a = (byte >> (shift + 1)) & 1;
        let b = (byte >> shift) & 1;
        0b1110_1111 ^ a ^ (b << 5)
    })
}
