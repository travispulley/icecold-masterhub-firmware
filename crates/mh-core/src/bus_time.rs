//! Bus time: the clock every unit of one MasterHub shares.

/// With no start-of-frame packet for this long by the unit's own timer, bus
/// time counts as not set.
pub const BUS_TRUST_MS: u32 = 1000;

/// The frame number is 11 bits: it wraps every 2048 ms.
const FRAMES: u32 = 2048;
/// An age at or past this is a time stamped ahead of the check (half the
/// clock's range).
const AHEAD: u32 = 0x8000_0000;

/// A 32-bit count of milliseconds whose low 11 bits are always the USB
/// frame number (`docs/per-led.md`, "Bus time"). The host sends the same
/// frame number to every unit on its bus each millisecond, so units that
/// agree on the high bits agree on the time; a host gives them the high bits
/// with `set`.
///
/// The frame number is read, never counted: a lost packet loses no time.
#[derive(Clone, Debug)]
pub struct BusTime {
    /// Bus time at the last start-of-frame packet.
    time: u32,
    /// The unit's own time at that packet; `None` until the first.
    stamp: Option<u32>,
    set: bool,
}

impl BusTime {
    /// Not set, and counting from the first frame number seen.
    pub const fn new() -> Self {
        BusTime {
            time: 0,
            stamp: None,
            set: false,
        }
    }

    /// A start-of-frame packet came at `now_ms` by the unit's own timer, and
    /// the frame number register reads `frame` (only its low 11 bits are
    /// looked at). Bus time advances by the difference to the last frame
    /// number, modulo 2048.
    pub fn sof(&mut self, now_ms: u32, frame: u16) {
        self.expire(now_ms);
        let ahead = (u32::from(frame)).wrapping_sub(self.time) % FRAMES;
        self.time = self.time.wrapping_add(ahead);
        self.stamp = Some(now_ms);
    }

    /// Call often: after `BUS_TRUST_MS` without a packet, bus time is not
    /// set any more. It keeps its count; only its high bits can no longer be
    /// trusted.
    pub fn expire(&mut self, now_ms: u32) {
        if let Some(stamp) = self.stamp {
            if (BUS_TRUST_MS..AHEAD).contains(&now_ms.wrapping_sub(stamp)) {
                self.set = false;
            }
        }
    }

    /// A USB bus reset: bus time is not set any more, and counts on.
    pub fn reset(&mut self) {
        self.set = false;
    }

    /// A host's estimate of bus time now. The low 11 bits stay the frame
    /// number; the high bits become those that bring bus time nearest the
    /// estimate, which may be up to about a second wrong either way.
    pub fn set(&mut self, estimate: u32) {
        let mut time = (estimate & !(FRAMES - 1)) | (self.time & (FRAMES - 1));
        if time.wrapping_sub(estimate) as i32 > (FRAMES / 2) as i32 {
            time = time.wrapping_sub(FRAMES);
        } else if estimate.wrapping_sub(time) as i32 > (FRAMES / 2) as i32 {
            time = time.wrapping_add(FRAMES);
        }
        self.time = time;
        self.set = true;
    }

    /// A host has set it, and nothing has taken the trust away since.
    pub fn is_set(&self) -> bool {
        self.set
    }

    /// Bus time at the last start-of-frame packet: its low 11 bits are that
    /// packet's frame number.
    pub fn at_sof(&self) -> u32 {
        self.time
    }

    /// Bus time at `now_ms`: the count at the last packet, carried on by the
    /// unit's own timer. So a frame is drawn on time when a packet is lost.
    pub fn now(&self, now_ms: u32) -> u32 {
        match self.stamp.map(|stamp| now_ms.wrapping_sub(stamp)) {
            Some(age) if age < AHEAD => self.time.wrapping_add(age),
            _ => self.time,
        }
    }
}

impl Default for BusTime {
    fn default() -> Self {
        Self::new()
    }
}
