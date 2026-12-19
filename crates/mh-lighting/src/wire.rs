//! The bytes the LED data line is driven with: one SPI byte per LED bit.

use crate::Rgb;

/// SPI bytes for one LED: 24 bits, one byte each.
pub const WIRE_BYTES_PER_LED: usize = 24;

/// The SPI byte for a 0 bit.
const ZERO: u8 = 0xc0;
/// The SPI byte for a 1 bit.
const ONE: u8 = 0xfc;

/// SPI bytes for a frame of `leds` LEDs: 24 each, then one zero byte.
/// Saturates at `usize::MAX` rather than overflow.
pub const fn wire_len(leds: usize) -> usize {
    leds.saturating_mul(WIRE_BYTES_PER_LED).saturating_add(1)
}

/// Writes the frame as SPI bytes into `out` and returns how many were
/// written: `wire_len(frame.len())`, or 0 with `out` untouched if it is too
/// short. Per LED the bytes green, red, blue, each most significant bit
/// first, each bit one SPI byte; one zero byte after the last LED.
pub fn encode(frame: &[Rgb], out: &mut [u8]) -> usize {
    let len = wire_len(frame.len());
    if out.len() < len {
        return 0;
    }
    for (led, bytes) in frame
        .iter()
        .zip(out.as_chunks_mut::<WIRE_BYTES_PER_LED>().0.iter_mut())
    {
        for (i, channel) in [led.g, led.r, led.b].into_iter().enumerate() {
            for bit in 0..8 {
                bytes[i * 8 + bit] = if channel & (0x80 >> bit) != 0 {
                    ONE
                } else {
                    ZERO
                };
            }
        }
    }
    out[len - 1] = 0;
    len
}
