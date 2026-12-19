//! A timeline: a loop of keyframes an LED plays on bus time, and the colour
//! it gives at any moment. The arithmetic is the contract's
//! (`docs/per-led.md`, "The colour of an LED on a timeline"): whole numbers
//! only, so a host that follows the same page gets the same colours.

use crate::Rgb;

pub use mh_protocol::MAX_KEYFRAMES;

/// One keyframe of a timeline.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Keyframe {
    /// Where in the loop it sits, in milliseconds from the loop's start.
    pub at: u16,
    /// The colour from here on.
    pub colour: Rgb,
    /// The keyframe before this one fades into it; without, the colour
    /// changes in one step when this keyframe is reached.
    pub fade: bool,
}

/// A loop of 1 to 8 keyframes, `period` milliseconds long.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Timeline {
    period: u16,
    len: u8,
    keys: [Keyframe; MAX_KEYFRAMES],
}

impl Timeline {
    /// `None` unless the period is 1 or more, there are 1 to 8 keyframes,
    /// each `at` is less than the period, and each is greater than the one
    /// before it.
    pub fn new(period: u16, keyframes: &[Keyframe]) -> Option<Self> {
        if period == 0 || keyframes.is_empty() || keyframes.len() > MAX_KEYFRAMES {
            return None;
        }
        if keyframes.iter().any(|k| k.at >= period)
            || keyframes.windows(2).any(|w| w[1].at <= w[0].at)
        {
            return None;
        }
        let mut keys = [Keyframe::default(); MAX_KEYFRAMES];
        keys[..keyframes.len()].copy_from_slice(keyframes);
        Some(Timeline {
            period,
            len: keyframes.len() as u8,
            keys,
        })
    }

    /// The length of the loop in milliseconds, 1 or more.
    pub fn period(&self) -> u16 {
        self.period
    }

    /// The keyframes, in order.
    pub fn keyframes(&self) -> &[Keyframe] {
        &self.keys[..usize::from(self.len)]
    }

    /// Where in the loop an LED is at bus time `bus`, for a loop that began
    /// at bus time `start` and an LED shifted by `phase`: 0 to `period - 1`.
    /// `bus - start` is read as a signed 32-bit number, so a start up to
    /// about 24.8 days away, in the past or the future, is read as such.
    pub fn position(&self, bus: u32, start: u32, phase: u16) -> u32 {
        let period = u32::from(self.period);
        // The same as (d + phase) mod period, without leaving 32 bits.
        let d = (bus.wrapping_sub(start) as i32).rem_euclid(i32::from(self.period)) as u32;
        (d + u32::from(phase) % period) % period
    }

    /// The colour at that moment, before brightness and the drive limit.
    pub fn colour_at(&self, bus: u32, start: u32, phase: u16) -> Rgb {
        let keys = self.keyframes();
        let n = keys.len();
        let period = u32::from(self.period);
        let pos = self.position(bus, start, phase);
        // The last keyframe at or before `pos`; before the first one, the
        // last keyframe of the loop still holds.
        let i = keys
            .iter()
            .rposition(|k| u32::from(k.at) <= pos)
            .unwrap_or(n - 1);
        let j = (i + 1) % n;
        let (from, to) = (keys[i], keys[j]);
        if n == 1 || !to.fade {
            return from.colour;
        }
        // How long the fade is and how far into it `pos` is, both counted
        // round the end of the loop.
        let wrapped = |later: u32, earlier: u32| (later + period - earlier) % period;
        let length = match wrapped(u32::from(to.at), u32::from(from.at)) {
            0 => period,
            l => l,
        };
        let into = wrapped(pos, u32::from(from.at));
        let mix =
            |a: u8, b: u8| ((u32::from(a) * (length - into) + u32::from(b) * into) / length) as u8;
        Rgb {
            r: mix(from.colour.r, to.colour.r),
            g: mix(from.colour.g, to.colour.g),
            b: mix(from.colour.b, to.colour.b),
        }
    }
}
