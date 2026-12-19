//! The Roller's behaviour: two encoders in, turn reports out. `Quadrature`
//! reads one encoder's two pins, `Rollers` keeps the steps of both waiting
//! until they are collected, and `RollerDevice` puts those together with the
//! host's output reports, feature GETs and the silent-host check. Nothing
//! here reads a clock or a pin; the caller hands in the levels and the time.

use crate::device::{Applied, Identity};
use crate::usb_watch::{Link, UsbWatch};
use mh_protocol::{
    get_reply, parse, roller_report, Command, Ignored, Roll, State, Unit, FEATURE_LEN, REPORT_LEN,
    ROLLERS,
};

/// Steps one roller can have waiting, each way. A step past it is dropped.
pub const ROLL_BACKLOG: i8 = 32;

/// How long steps may wait with no report taken, in milliseconds. Steps the
/// host has not collected by then are dropped.
pub const ROLL_STALE_MS: u32 = 100;

/// Which pin moved first in a half cycle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lead {
    /// Pin A moved first.
    A,
    /// Pin B moved first.
    B,
}

/// The decoder for one encoder's two pins. It counts quarter steps, +1 when
/// pin A is leading and -1 when pin B is leading, and gives a half cycle when
/// the pins reach an equal state (both low or both high) with two of them
/// counted the same way. Out and back, chatter on one pin, and a start
/// between two equal states count nothing.
#[derive(Clone, Debug, Default)]
pub struct Quadrature {
    /// The levels `update` last saw; `None` before the first look.
    last: Option<(bool, bool)>,
    /// The quarter steps counted since the pins were last equal.
    count: i8,
}

impl Quadrature {
    /// A decoder that has not looked at the pins yet.
    pub const fn new() -> Self {
        Quadrature {
            last: None,
            count: 0,
        }
    }

    /// The levels of the two pins as they are now. Call it on every change of
    /// either pin, or as often as wanted with unchanged levels: repeats count
    /// nothing. The first call only remembers the levels. Gives `Some` when
    /// the pins have just gone from one equal state to the other, and which
    /// pin moved first.
    pub fn update(&mut self, a: bool, b: bool) -> Option<Lead> {
        let Some((last_a, last_b)) = self.last else {
            self.last = Some((a, b));
            return None;
        };
        if (a, b) == (last_a, last_b) {
            return None;
        }
        self.last = Some((a, b));
        if a != last_a && b != last_b {
            // Both moved: an edge was missed, so nothing here can be trusted.
            self.count = 0;
            return None;
        }
        // A change of A counts +1 when the pins are now unequal, a change of
        // B when they are now equal: the cycle 00, 10, 11, 01, 00 is +1 at
        // every change.
        let forward = if a != last_a { a != b } else { a == b };
        self.count = self.count.saturating_add(if forward { 1 } else { -1 });
        if a != b {
            return None;
        }
        let lead = match self.count {
            2 => Some(Lead::A),
            -2 => Some(Lead::B),
            _ => None,
        };
        self.count = 0;
        lead
    }
}

/// Both rollers of a Roller: a decoder and the steps waiting for each.
#[derive(Clone, Debug, Default)]
pub struct Rollers {
    decoders: [Quadrature; ROLLERS],
    /// Steps waiting for each roller; positive is `Down`.
    waiting: [i8; ROLLERS],
}

impl Rollers {
    /// Two rollers that have not looked at their pins and have nothing waiting.
    pub const fn new() -> Self {
        Rollers {
            decoders: [const { Quadrature::new() }; ROLLERS],
            waiting: [0; ROLLERS],
        }
    }

    /// The levels of roller `roller`'s two pins as they are now (see
    /// `Quadrature::update`). A half cycle is one step: on roller 0 `Down`
    /// when pin A led and `Up` when pin B led, on roller 1 the other way
    /// round. At most `ROLL_BACKLOG` steps wait each way; one past that is
    /// dropped. A `roller` that does not exist is ignored.
    pub fn pins(&mut self, roller: usize, a: bool, b: bool) {
        let (Some(decoder), Some(waiting)) =
            (self.decoders.get_mut(roller), self.waiting.get_mut(roller))
        else {
            return;
        };
        let Some(lead) = decoder.update(a, b) else {
            return;
        };
        let down = (lead == Lead::A) == (roller == 0);
        if down {
            *waiting = waiting.saturating_add(1).min(ROLL_BACKLOG);
        } else {
            *waiting = waiting.saturating_sub(1).max(-ROLL_BACKLOG);
        }
    }

    /// The next turn report, if any step waits: each roller with steps waiting
    /// moves one step, `Down` for a positive count and `Up` for a negative
    /// one, and its count moves one towards 0. `None` when nothing waits.
    pub fn report(&mut self) -> Option<[u8; REPORT_LEN]> {
        if !self.any_waiting() {
            return None;
        }
        let mut rolls = [Roll::Still; ROLLERS];
        for (roll, waiting) in rolls.iter_mut().zip(self.waiting.iter_mut()) {
            *roll = match *waiting {
                0 => Roll::Still,
                w if w > 0 => Roll::Down,
                _ => Roll::Up,
            };
            *waiting -= waiting.signum();
        }
        Some(roller_report(rolls))
    }

    /// Whether any step waits for a report.
    pub fn any_waiting(&self) -> bool {
        self.waiting.iter().any(|&w| w != 0)
    }

    /// Drops every waiting step. The remembered pin levels stay.
    pub fn clear(&mut self) {
        self.waiting = [0; ROLLERS];
    }
}

/// The behaviour of one Roller Module: output reports in, feature replies and
/// turn reports out.
pub struct RollerDevice<'a> {
    identity: Identity<'a>,
    watch: UsbWatch,
    rollers: Rollers,
    /// The time of the first `poll` that found steps waiting with no report
    /// taken since, or `None` while nothing waits or a report has just been
    /// taken.
    waiting_since: Option<u32>,
}

impl<'a> RollerDevice<'a> {
    /// A Roller with the given identity, no host seen yet and nothing waiting.
    pub fn new(identity: Identity<'a>) -> Self {
        RollerDevice {
            identity,
            watch: UsbWatch::new(),
            rollers: Rollers::new(),
            waiting_since: None,
        }
    }

    /// An output report from the host. A vendor service command is
    /// recognised and refused; the Roller has no Lighting, so nothing else
    /// does anything. Never panics.
    pub fn output_report(&mut self, report: &[u8]) -> Result<Applied, Ignored> {
        match parse(Unit::Roller, report)? {
            Command::Refused(byte) => Ok(Applied::Refused(byte)),
            // The parser gives nothing else for a Roller.
            _ => Err(Ignored::Unknown(report.get(1).copied().unwrap_or(0))),
        }
    }

    /// The reply to a feature GET of `id`.
    pub fn feature(&self, id: u8) -> [u8; FEATURE_LEN] {
        let state = State {
            loader: self.identity.loader,
            backup: self.identity.backup,
            crc: self.identity.crc,
            serial: self.identity.serial,
            device_info: self.identity.device_info,
            brightness: &[],
            effects: &[],
            fader_positions: &[],
            orientation: 0,
            config: self.identity.config,
        };
        get_reply(Unit::Roller, id, &state)
    }

    /// A start-of-frame packet was seen at `now_ms`. Call it once for each
    /// packet, never with a time already handed in (see `UsbWatch::sof`).
    pub fn sof(&mut self, now_ms: u32) {
        self.watch.sof(now_ms);
    }

    /// The levels of roller `roller`'s two pins as they are now (see
    /// `Rollers::pins`). Call it on every edge of either pin.
    pub fn pins(&mut self, roller: usize, a: bool, b: bool) {
        self.rollers.pins(roller, a, b);
    }

    /// Call often (every millisecond is fine). Drops every waiting step while
    /// the host is gone, and also when the host is there but has taken no
    /// report for `ROLL_STALE_MS` while steps waited (no program has the
    /// device open): a turn nobody was there to see is not replayed.
    pub fn poll(&mut self, now_ms: u32) {
        if self.watch.link(now_ms) == Link::Down {
            self.rollers.clear();
            self.waiting_since = None;
            return;
        }
        if !self.rollers.any_waiting() {
            self.waiting_since = None;
            return;
        }
        match self.waiting_since {
            None => self.waiting_since = Some(now_ms),
            Some(since) if now_ms.wrapping_sub(since) >= ROLL_STALE_MS => {
                self.rollers.clear();
                self.waiting_since = None;
            }
            Some(_) => {}
        }
    }

    /// The next turn report to send, if any. Each is handed out once; the
    /// binary calls it when the interrupt IN endpoint is free and sends what
    /// it gets at once. Taking a report gives the steps still waiting a fresh
    /// `ROLL_STALE_MS`, counted from the next `poll`.
    pub fn input_report(&mut self) -> Option<[u8; REPORT_LEN]> {
        let report = self.rollers.report();
        if report.is_some() {
            self.waiting_since = None;
        }
        report
    }
}
