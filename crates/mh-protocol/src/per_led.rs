//! The reports of every LED its own, an addition of ours: bus time (`82`),
//! timelines (`83`), a source for each LED (`84`) and the commit (`85`).
//! `docs/per-led.md` is the contract; the byte layouts here are its tables.

use crate::{Command, Ignored, Unit, REPORT_ID_INPUT, REPORT_LEN};

/// How many timelines a unit holds, in slots 0 to 15.
pub const TIMELINE_SLOTS: usize = 16;
/// Most keyframes a timeline holds.
pub const MAX_KEYFRAMES: usize = 8;
/// Most LEDs one `84` report can give a timeline: one phase each, and the
/// last ends at byte 63.
pub const MAX_LEDS_PER_SOURCE: usize = 27;
/// The contract version a unit reports in its `82` reply.
pub const PER_LED_VERSION: u8 = 1;

const KEYFRAME_LEN: usize = 6;
const FADE: u8 = 0x01;

/// What a host asked about bus time (`82`). Either way the unit answers with
/// [`bus_time_report`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BusTimeRequest {
    /// Say what bus time is.
    Ask,
    /// Take the high bits that bring bus time nearest this estimate.
    Set(u32),
}

/// One keyframe of a timeline as an `83` report carries it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Keyframe {
    /// Where in the loop it sits, in milliseconds; less than the period.
    pub at: u16,
    /// Red, green and blue.
    pub rgb: [u8; 3],
    /// The keyframe before this one fades into it.
    pub fade: bool,
}

/// The keyframes of an `83` report, already checked: none for a period of 0,
/// else 1 to 8, each `at` less than the period and greater than the one
/// before.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Keyframes<'a>(&'a [u8]);

impl<'a> Keyframes<'a> {
    /// How many there are.
    pub fn len(&self) -> usize {
        self.0.len() / KEYFRAME_LEN
    }

    /// True for the report that empties a slot.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The keyframes in order.
    pub fn iter(&self) -> impl Iterator<Item = Keyframe> + 'a {
        self.0
            .as_chunks::<KEYFRAME_LEN>()
            .0
            .iter()
            .map(|k| Keyframe {
                at: u16::from_le_bytes([k[0], k[1]]),
                rgb: [k[2], k[3], k[4]],
                fade: k[5] & FADE != 0,
            })
    }
}

/// The phases of an `84` report: one for each LED, in milliseconds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Phases<'a>(&'a [u8]);

impl<'a> Phases<'a> {
    /// How many there are: the report's LED count.
    pub fn len(&self) -> usize {
        self.0.len() / 2
    }

    /// Never true for a report that parsed: the count is 1 or more.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The phases in LED order.
    pub fn iter(&self) -> impl Iterator<Item = u16> + 'a {
        self.0
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| u16::from_le_bytes(*p))
    }
}

/// The source an `84` report gives its LEDs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LedSource<'a> {
    /// Their Light's Effect: the LEDs are given back.
    Effect,
    /// A timeline.
    Timeline {
        /// The slot it is in, 0 to 15.
        slot: usize,
        /// The bus time its loop began.
        start: u32,
        /// One phase for each LED.
        phases: Phases<'a>,
    },
}

/// What an `85` report asks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Commit {
    /// Make what is staged live before the first frame drawn at this bus
    /// time or later.
    At(u32),
    /// Make it live before the next frame.
    Now,
    /// Drop a waiting commit and what is staged.
    Forget,
}

fn le32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// `82`: byte 2 the mode, and for a set the estimate in bytes 3 to 6.
pub(crate) fn bus_time(report: &[u8]) -> Result<Command<'_>, Ignored> {
    match *report.get(2).ok_or(Ignored::TooShort)? {
        0 => Ok(Command::BusTime(BusTimeRequest::Ask)),
        1 => {
            let estimate = report.get(3..7).ok_or(Ignored::TooShort)?;
            Ok(Command::BusTime(BusTimeRequest::Set(le32(estimate))))
        }
        _ => Err(Ignored::BadMode),
    }
}

/// `83`: byte 2 the slot, 3 and 4 the period, 5 the number of keyframes,
/// then six bytes for each.
pub(crate) fn timeline(report: &[u8]) -> Result<Command<'_>, Ignored> {
    if report.len() < 6 {
        return Err(Ignored::TooShort);
    }
    let slot = usize::from(report[2]);
    if slot >= TIMELINE_SLOTS {
        return Err(Ignored::BadSlot);
    }
    let period = u16::from_le_bytes([report[3], report[4]]);
    let n = usize::from(report[5]);
    if (period == 0) != (n == 0) || n > MAX_KEYFRAMES {
        return Err(Ignored::BadTimeline);
    }
    let keyframes = Keyframes(
        report
            .get(6..6 + KEYFRAME_LEN * n)
            .ok_or(Ignored::TooShort)?,
    );
    let mut before = None;
    for (key, bytes) in keyframes
        .iter()
        .zip(keyframes.0.as_chunks::<KEYFRAME_LEN>().0)
    {
        if key.at >= period || before.is_some_and(|b| key.at <= b) || bytes[5] & !FADE != 0 {
            return Err(Ignored::BadTimeline);
        }
        before = Some(key.at);
    }
    Ok(Command::Timeline {
        slot,
        period,
        keyframes,
    })
}

/// `84`: byte 2 the first LED, 3 the count, 4 the source; for a timeline 5
/// the slot, 6 to 9 the start, then two bytes of phase for each LED.
pub(crate) fn source(unit: Unit, report: &[u8]) -> Result<Command<'_>, Ignored> {
    if report.len() < 5 {
        return Err(Ignored::TooShort);
    }
    let first = usize::from(report[2]);
    let count = usize::from(report[3]);
    if count == 0 {
        return Err(Ignored::BadLedRange);
    }
    let source = match report[4] {
        0 => LedSource::Effect,
        1 => {
            if count > MAX_LEDS_PER_SOURCE {
                return Err(Ignored::BadLedRange);
            }
            let phases = report.get(10..10 + 2 * count).ok_or(Ignored::TooShort)?;
            let slot = usize::from(report[5]);
            if slot >= TIMELINE_SLOTS {
                return Err(Ignored::BadSlot);
            }
            LedSource::Timeline {
                slot,
                start: le32(&report[6..10]),
                phases: Phases(phases),
            }
        }
        _ => return Err(Ignored::BadSource),
    };
    if first + count > unit.leds() {
        return Err(Ignored::BadLedRange);
    }
    Ok(Command::Source {
        first,
        count,
        source,
    })
}

/// `85`: byte 2 the mode, and for a commit at a bus time that time in bytes
/// 3 to 6.
pub(crate) fn commit(report: &[u8]) -> Result<Command<'_>, Ignored> {
    match *report.get(2).ok_or(Ignored::TooShort)? {
        0 => {
            let at = report.get(3..7).ok_or(Ignored::TooShort)?;
            Ok(Command::Commit(Commit::At(le32(at))))
        }
        1 => Ok(Command::Commit(Commit::Now)),
        2 => Ok(Command::Commit(Commit::Forget)),
        _ => Err(Ignored::BadMode),
    }
}

/// What a unit says of its bus time and its commits in an `82` reply.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BusTimeReply {
    /// Bus time is set: its high bits came from a host and can be trusted.
    pub set: bool,
    /// A commit is waiting for its bus time.
    pub waiting: bool,
    /// Bus time when the report was built.
    pub time: u32,
    /// Commits carried out since power-up, modulo 256.
    pub commits: u8,
}

/// The input report that answers every `82`: report id, `82`, the payload
/// length 9 as two little-endian bytes, the flags (bit 0 set, bit 1 a commit
/// waiting), bus time as a little-endian `u32`, the commit count, the
/// contract version, the number of timeline slots and the keyframes a
/// timeline.
pub fn bus_time_report(reply: BusTimeReply) -> [u8; REPORT_LEN] {
    let mut out = [0u8; REPORT_LEN];
    out[0] = REPORT_ID_INPUT;
    out[1] = 0x82;
    out[2] = 9;
    out[4] = u8::from(reply.set) | u8::from(reply.waiting) << 1;
    out[5..9].copy_from_slice(&reply.time.to_le_bytes());
    out[9] = reply.commits;
    out[10] = PER_LED_VERSION;
    out[11] = TIMELINE_SLOTS as u8;
    out[12] = MAX_KEYFRAMES as u8;
    out
}
