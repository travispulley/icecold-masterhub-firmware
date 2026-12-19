//! Notices when the USB host has gone silent.

/// With no start-of-frame packet for this long, the host counts as gone.
pub const USB_SILENCE_MS: u32 = 100;

/// Whether the host is talking to the Base.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Link {
    /// Start-of-frame packets are arriving.
    Up,
    /// None for `USB_SILENCE_MS`, or none yet.
    Down,
}

/// Ages at or past this are a packet stamped ahead of the check (half the
/// clock's range).
const AHEAD: u32 = 0x8000_0000;

/// Watches the start-of-frame packets the host sends every millisecond and
/// says when they stop. The clock is a wrapping millisecond counter.
#[derive(Clone, Debug)]
pub struct UsbWatch {
    /// When the last packet came, or `None` while the link is down. Dropping
    /// it at the first Down answer is what keeps a wrapped clock from making
    /// an old packet look new again.
    last_sof: Option<u32>,
    /// The stamp `link` last declared silent, until a `sof` with another
    /// stamp; that stamp handed in again is not taken as a new packet.
    spent: Option<u32>,
}

impl UsbWatch {
    /// A watch that answers Down until the first packet.
    pub const fn new() -> Self {
        Self {
            last_sof: None,
            spent: None,
        }
    }

    /// A start-of-frame packet was seen at `now_ms`. Call it once for each
    /// packet, with that packet's time.
    ///
    /// `sof` is called from the USB interrupt (or from the main loop with a
    /// time the interrupt recorded) and `link` from the main loop, so their
    /// clock readings may be taken a moment apart, in either order. A stamp
    /// that `link` has already declared silent is ignored if it is handed in
    /// again; any other stamp counts as a new packet.
    pub fn sof(&mut self, now_ms: u32) {
        if self.spent == Some(now_ms) {
            return;
        }
        self.spent = None;
        self.last_sof = Some(now_ms);
    }

    /// Up while the last packet is less than `USB_SILENCE_MS` old (by wrapping
    /// subtraction). A packet stamped ahead of `now_ms`, because the clock was
    /// read a moment before the packet came in, counts as fresh: it is at
    /// least as new as `now_ms`. Once it answers Down it stays Down until
    /// `sof` brings a new stamp, however far the clock runs; for that to hold,
    /// `link` must be called at least once every 24 days (the LED loop calls
    /// it every few milliseconds).
    pub fn link(&mut self, now_ms: u32) -> Link {
        match self.last_sof {
            Some(last) => {
                let age = now_ms.wrapping_sub(last);
                // Down only for USB_SILENCE_MS <= age < 2^31; an age of 2^31
                // or more is a packet stamped ahead of `now_ms`.
                if !(USB_SILENCE_MS..AHEAD).contains(&age) {
                    Link::Up
                } else {
                    self.last_sof = None;
                    self.spent = Some(last);
                    Link::Down
                }
            }
            None => Link::Down,
        }
    }
}

impl Default for UsbWatch {
    fn default() -> Self {
        Self::new()
    }
}
