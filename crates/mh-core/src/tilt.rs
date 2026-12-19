//! Which way round the Base stands, decided from the tilt sensor's samples.
//!
//! What is known about the two orientations, horizontal and vertical, and
//! which of the sensor's axes goes with each, is in `docs/hardware/base.md`,
//! "The tilt sensor"; `TiltConfig::DEFAULT` follows it. The rule below is
//! this firmware's own; it is a first guess and its numbers are to be tuned
//! on a real Base.

/// Turns the six data bytes read from the tilt sensor into one sample for
/// `Tilt::sample`: X, Y, Z, each a sign-extended 12-bit value (-2048 to
/// 2047), 1024 per g at the range `docs/hardware/base.md` gives.
///
/// The bytes are X, Y, Z, each low byte first, as "The tilt sensor" in
/// `docs/hardware/base.md` describes them; an axis is the high byte times 16
/// plus the top four bits of the low byte. The bottom four bits of each low
/// byte are ignored, the new-data bit (bit 0) included: the caller decides
/// what to do with the new-data bits. Read as a plain 16-bit number, each
/// pair would be 16 times too large.
pub fn decode_sample(raw: [u8; 6]) -> [i16; 3] {
    let [x_lo, x_hi, y_lo, y_hi, z_lo, z_hi] = raw;
    // The 12 bits sit at the top of the pair: an arithmetic shift brings
    // them down and keeps the sign.
    let axis = |lo: u8, hi: u8| i16::from_le_bytes([lo, hi]) >> 4;
    [axis(x_lo, x_hi), axis(y_lo, y_hi), axis(z_lo, z_hi)]
}

/// Which way round the Base stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Orientation {
    /// Gravity pulls along the horizontal axis (X by default).
    Horizontal,
    /// Gravity pulls along the vertical axis (Y by default).
    Vertical,
}

impl Orientation {
    /// The state byte a host sees in the tilt report and in GET `35`: 1 and 0.
    pub const fn wire(self) -> u8 {
        match self {
            Orientation::Horizontal => 1,
            Orientation::Vertical => 0,
        }
    }
}

/// The settings of the decision rule.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TiltConfig {
    /// Taken off each sample first: what the sensor reads on each axis when it
    /// should read 0.
    pub offset: [i16; 3],
    /// The axis (0, 1, 2 for X, Y, Z) gravity pulls along when the Base stands
    /// horizontal. An index over 2 is read as 2.
    pub horizontal_axis: usize,
    /// The same for vertical.
    pub vertical_axis: usize,
    /// Counts an axis must reach, either sign, to decide.
    pub enter: i16,
    /// The deciding axis must read at least this many times the other one.
    pub dominance: u8,
    /// How long a new reading must hold before it counts.
    pub settle_ms: u32,
}

impl TiltConfig {
    /// No offset, X horizontal, Y vertical, 64 counts (about 3.6 degrees of
    /// lean), twice the other axis, 200 ms. The thresholds are a first guess,
    /// to be tuned on a real Base.
    pub const DEFAULT: TiltConfig = TiltConfig {
        offset: [0, 0, 0],
        horizontal_axis: 0,
        vertical_axis: 1,
        enter: 64,
        dominance: 2,
        settle_ms: 200,
    };
}

/// Decides which way round the Base stands from a stream of samples.
///
/// The rule. A sample with all three axes 0 is ignored: it changes nothing,
/// the pending reading included. Otherwise the offset comes off each axis (in
/// arithmetic that cannot overflow), `h` is the absolute value on the
/// horizontal axis and `v` on the vertical axis. The sample reads Horizontal
/// when `h >= enter` and `h >= dominance * v`, Vertical when `v >= enter` and
/// `v >= dominance * h`, and nothing when neither holds or both do. A reading
/// of nothing, or one equal to the settled orientation, clears the pending
/// reading. A reading that differs from the settled orientation becomes the
/// pending reading, with the time it was first seen, unless it is already
/// pending; once it has been pending for `settle_ms` or more (wrapping
/// subtraction of the clock) it becomes the settled orientation. A Base lying
/// flat reads nothing, so the last orientation stays.
#[derive(Clone, Debug)]
pub struct Tilt {
    config: TiltConfig,
    /// The orientation that has held long enough, once there is one.
    settled: Option<Orientation>,
    /// A reading that differs from `settled`, and when it was first seen.
    pending: Option<(Orientation, u32)>,
}

impl Tilt {
    /// A decision that has settled nothing yet.
    pub const fn new(config: TiltConfig) -> Self {
        Self {
            config,
            settled: None,
            pending: None,
        }
    }

    /// Feed one sample taken at `now_ms`, a wrapping millisecond clock. The
    /// sample is X, Y, Z in sensor counts, 1024 per g at the range
    /// `docs/hardware/base.md` gives: the scale `decode_sample` returns, so
    /// pass the sensor's data bytes through it. Returns the new orientation
    /// when the settled one changes, the first one included; otherwise
    /// `None`.
    pub fn sample(&mut self, now_ms: u32, xyz: [i16; 3]) -> Option<Orientation> {
        if xyz == [0, 0, 0] {
            return None;
        }
        let reading = self.read(xyz);
        let reading = match reading {
            Some(r) if Some(r) != self.settled => r,
            _ => {
                self.pending = None;
                return None;
            }
        };
        let since = match self.pending {
            Some((o, since)) if o == reading => since,
            _ => now_ms,
        };
        if now_ms.wrapping_sub(since) >= self.config.settle_ms {
            self.settled = Some(reading);
            self.pending = None;
            Some(reading)
        } else {
            self.pending = Some((reading, since));
            None
        }
    }

    /// The settled orientation, `None` until one has settled.
    pub fn orientation(&self) -> Option<Orientation> {
        self.settled
    }

    /// What one sample reads on its own, before any waiting.
    fn read(&self, xyz: [i16; 3]) -> Option<Orientation> {
        let c = &self.config;
        let along = |axis: usize| {
            let i = axis.min(2);
            (i32::from(xyz[i]) - i32::from(c.offset[i])).abs()
        };
        let h = along(c.horizontal_axis);
        let v = along(c.vertical_axis);
        let enter = i32::from(c.enter);
        let dominance = i32::from(c.dominance);
        let horizontal = h >= enter && h >= dominance * v;
        let vertical = v >= enter && v >= dominance * h;
        match (horizontal, vertical) {
            (true, false) => Some(Orientation::Horizontal),
            (false, true) => Some(Orientation::Vertical),
            _ => None,
        }
    }
}
