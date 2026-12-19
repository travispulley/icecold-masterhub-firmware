//! The Effects. Each is a pure function of the time, the LED's position in
//! its Light, the number of LEDs in the Light, the colour and the speed.
//! Integer arithmetic only.

use crate::Rgb;
use mh_protocol::Effect;

const DARK: Rgb = Rgb { r: 0, g: 0, b: 0 };

/// Steps in the colour wheel: three crossfades of 512.
pub(crate) const WHEEL_STEPS: u32 = 1536;

/// The seven colours of Cycling and Random.
const PALETTE: [Rgb; 7] = [
    Rgb { r: 255, g: 0, b: 0 },
    Rgb {
        r: 255,
        g: 255,
        b: 0,
    },
    Rgb { r: 0, g: 255, b: 0 },
    Rgb {
        r: 0,
        g: 255,
        b: 255,
    },
    Rgb { r: 0, g: 0, b: 255 },
    Rgb {
        r: 255,
        g: 0,
        b: 255,
    },
    Rgb {
        r: 255,
        g: 255,
        b: 255,
    },
];

/// The period for a speed: `base_ms * (150 - speed) / 100`, never 0.
/// Speeds above 100 count as 100.
pub(crate) fn period(base_ms: u32, speed: u8) -> u32 {
    let speed = speed.min(100) as u64;
    ((base_ms as u64 * (150 - speed) / 100) as u32).max(1)
}

/// A colour on the wheel. Step 0 is red, 512 green, 1024 blue; `step` wraps
/// at 1536. Within a crossfade one channel falls and the next rises, and the
/// three channels always sum to 255.
pub(crate) fn wheel(step: u32) -> Rgb {
    let step = step % WHEEL_STEPS;
    let (leg, s) = (step / 512, step % 512);
    let falling = (255 * (512 - s) / 512) as u8;
    let rising = 255 - falling;
    match leg {
        0 => Rgb {
            r: falling,
            g: rising,
            b: 0,
        },
        1 => Rgb {
            r: 0,
            g: falling,
            b: rising,
        },
        _ => Rgb {
            r: rising,
            g: 0,
            b: falling,
        },
    }
}

fn scale(colour: Rgb, num: u32, den: u32) -> Rgb {
    let s = |c: u8| (c as u64 * num as u64 / den as u64) as u8;
    Rgb {
        r: s(colour.r),
        g: s(colour.g),
        b: s(colour.b),
    }
}

/// Position of `t_ms` within a period, as a wheel step.
fn hue_at(t_ms: u32, period: u32) -> u32 {
    ((t_ms % period) as u64 * WHEEL_STEPS as u64 / period as u64) as u32
}

pub(crate) fn breathing(t_ms: u32, colour: Rgb, speed: u8) -> Rgb {
    let period = period(3000, speed);
    let half = (period / 2).max(1);
    let phase = t_ms % period;
    let ramp = if phase < half { phase } else { period - phase };
    scale(colour, ramp.min(half), half)
}

/// The colour for the first half of the period, dark for the second.
fn blink(t_ms: u32, colour: Rgb, period: u32) -> Rgb {
    if (t_ms % period) as u64 * 2 < period as u64 {
        colour
    } else {
        DARK
    }
}

pub(crate) fn strobe(t_ms: u32, colour: Rgb, speed: u8) -> Rgb {
    blink(t_ms, colour, period(1000, speed))
}

pub(crate) fn spring(t_ms: u32, colour: Rgb, speed: u8) -> Rgb {
    blink(t_ms, colour, period(200, speed))
}

pub(crate) fn cycling(t_ms: u32, speed: u8) -> Rgb {
    let step = t_ms / period(1000, speed);
    PALETTE[step as usize % PALETTE.len()]
}

/// A well-mixed 32-bit hash of a step number.
fn hash(step: u32) -> u32 {
    let mut x = step.wrapping_add(0x9e37_79b9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    x = x.wrapping_mul(0xc2b2_ae35);
    x ^ (x >> 16)
}

fn raw_pick(step: u32) -> usize {
    hash(step) as usize % PALETTE.len()
}

/// The palette index for a step. Even steps take the hash as it is. Odd steps
/// take the first colour after their own hash that is neither neighbour's, so
/// no two consecutive steps ever match, and the answer needs no history.
fn random_index(step: u32) -> usize {
    let own = raw_pick(step);
    if step.is_multiple_of(2) {
        return own;
    }
    let (before, after) = (
        raw_pick(step.wrapping_sub(1)),
        raw_pick(step.wrapping_add(1)),
    );
    (0..PALETTE.len())
        .map(|k| (own + k) % PALETTE.len())
        .find(|&i| i != before && i != after)
        .unwrap_or(own)
}

pub(crate) fn random(t_ms: u32, speed: u8) -> Rgb {
    PALETTE[random_index(t_ms / period(1000, speed))]
}

/// Every LED the same hue; the hue goes once round the wheel.
pub(crate) fn wave(t_ms: u32, speed: u8) -> Rgb {
    wheel(hue_at(t_ms, period(6000, speed)))
}

/// Every third LED shows the colour; the pattern moves one LED each step.
pub(crate) fn water(t_ms: u32, led: usize, colour: Rgb, speed: u8) -> Rgb {
    let step = (t_ms / period(150, speed)) as usize % 3;
    if (led % 3 + 3 - step).is_multiple_of(3) {
        colour
    } else {
        DARK
    }
}

/// The whole wheel spread along the Light, turning once, the colours moving
/// towards higher LEDs.
pub(crate) fn rainbow(t_ms: u32, led: usize, leds: usize, speed: u8) -> Rgb {
    let leds = leds.max(1) as u64;
    let led = (led as u64).min(leds);
    let along = (led.saturating_mul(WHEEL_STEPS as u64) / leds) as u32 % WHEEL_STEPS;
    let turn = hue_at(t_ms, period(6000, speed));
    wheel(along + WHEEL_STEPS - turn)
}

/// Draws one Light: `out` is the Light's own LEDs.
pub(crate) fn render_light(effect: Effect, t_ms: u32, colour: Rgb, speed: u8, out: &mut [Rgb]) {
    let leds = out.len();
    for (i, led) in out.iter_mut().enumerate() {
        *led = match effect {
            Effect::Off => DARK,
            Effect::Static => colour,
            Effect::Breathing => breathing(t_ms, colour, speed),
            Effect::Strobe => strobe(t_ms, colour, speed),
            Effect::Spring => spring(t_ms, colour, speed),
            Effect::Cycling => cycling(t_ms, speed),
            Effect::Random => random(t_ms, speed),
            Effect::Wave => wave(t_ms, speed),
            Effect::Water => water(t_ms, i, colour, speed),
            Effect::Rainbow => rainbow(t_ms, i, leds, speed),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgb = Rgb { r: 255, g: 0, b: 0 };

    #[test]
    fn no_per_effect_function_panics_on_extreme_arguments() {
        for speed in [0u8, 100] {
            for t in [0, 1, u32::MAX - 1, u32::MAX] {
                let _ = breathing(t, RED, speed);
                let _ = strobe(t, RED, speed);
                let _ = spring(t, RED, speed);
                let _ = cycling(t, speed);
                let _ = random(t, speed);
                let _ = wave(t, speed);
                for led in [0, 1, usize::MAX - 1, usize::MAX] {
                    let _ = water(t, led, RED, speed);
                    for leds in [0, 1, 22, usize::MAX] {
                        let _ = rainbow(t, led, leds, speed);
                    }
                }
                for effect in (0..=9u8).filter_map(|e| Effect::try_from(e).ok()) {
                    render_light(effect, t, RED, speed, &mut []);
                    render_light(effect, t, RED, speed, &mut [DARK; 5]);
                }
            }
        }
        let _ = wheel(u32::MAX);
        let _ = period(u32::MAX, 0);
        let _ = period(0, 255);
    }
}
