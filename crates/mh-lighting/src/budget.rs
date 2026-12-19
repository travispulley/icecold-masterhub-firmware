//! The limit on total LED drive.

use crate::Rgb;

/// The vendor's worst case: every channel of every LED at 110 of 255. `[vendor-behaviour]`
pub const fn vendor_budget(leds: usize) -> u32 {
    (leds as u32).saturating_mul(3 * 110)
}

/// Scales the whole frame down, all channels alike, until the sum of its
/// channels is within `budget`. A frame already within budget is left alone.
///
/// Each channel becomes `c * budget / sum`, rounded down, so the new sum can
/// only be at or under the budget.
pub fn limit(frame: &mut [Rgb], budget: u32) {
    let sum: u64 = frame
        .iter()
        .map(|c| c.r as u64 + c.g as u64 + c.b as u64)
        .sum();
    if sum <= budget as u64 {
        return;
    }
    let scale = |c: u8| (c as u64 * budget as u64 / sum) as u8;
    for c in frame.iter_mut() {
        *c = Rgb {
            r: scale(c.r),
            g: scale(c.g),
            b: scale(c.b),
        };
    }
}
