//! The Base's behaviour in one place: output reports in; LED frames, feature
//! replies and input reports out. Nothing here reads a clock or touches a
//! chip; the caller hands in the time and the USB frame number and carries
//! out what `poll` answers.

use crate::accel::AccelStream;
use crate::bus_time::BusTime;
use crate::tilt::Orientation;
use crate::usb_watch::{Link, UsbWatch};
use mh_lighting::{Keyframe, Lighting, Rgb, Timeline};
use mh_protocol::{
    bus_time_report, get_reply, parse, tilt_report, BusTimeReply, BusTimeRequest, Command, Commit,
    Effect, Ignored, Image, LedSource, Lights, State, Unit, FEATURE_LEN, MAX_KEYFRAMES,
    MAX_LEDS_PER_REPORT, MAX_LEDS_PER_SOURCE, REPORT_LEN,
};

/// A new frame is drawn this often while the host is there: at every bus
/// time divisible by it.
pub const FRAME_MS: u32 = 20;
/// The tilt report is repeated this often while the host is there.
pub const TILT_REPEAT_MS: u32 = 500;

/// What the unit reports about itself and cannot change: read from its flash
/// by the caller.
#[derive(Clone, Copy, Debug)]
pub struct Identity<'a> {
    /// Checksum and version of the loader (GET `2d`).
    pub loader: Image<'a>,
    /// Checksum and version of the backup copy of the application (GET `2f`).
    pub backup: Image<'a>,
    /// Checksum of the running application.
    pub crc: [u8; 4],
    /// The serial (GET `30`).
    pub serial: &'a [u8],
    /// The device info byte (GET `31`).
    pub device_info: u8,
    /// The bytes GET `36` carries.
    pub config: &'a [u8],
}

/// What an output report did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Applied {
    /// It changed the Lighting.
    Lighting,
    /// A vendor service command, recognised and not carried out.
    Refused(u8),
    /// It changed the accelerometer stream.
    Accel,
    /// It asked or set bus time; a reply is waiting to be taken.
    BusTime,
}

/// What to do with the LED strip after a `poll`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Leds {
    /// Nothing: the strip keeps what it shows.
    Hold,
    /// Send the frame `poll` filled in.
    Draw,
    /// Send the frame `poll` filled in, which is all dark, and expect no more
    /// until the host is back.
    Black,
}

/// The behaviour of one unit with `N` LEDs in `L` Lights.
pub struct Device<'a, const N: usize, const L: usize> {
    unit: Unit,
    lighting: Lighting<N, L>,
    identity: Identity<'a>,
    watch: UsbWatch,
    /// The settled orientation, once one is known.
    orientation: Option<Orientation>,
    /// A tilt report is waiting to be taken.
    tilt_pending: bool,
    /// When `poll` last queued a tilt report; `None` while the link is Down
    /// and until the first one after it comes Up.
    tilt_queued_at: Option<u32>,
    /// The strip has been blacked since it was last drawn.
    blacked: bool,
    /// The bus time of the last frame drawn; `None` until one is, and again
    /// after a host set bus time.
    drawn: Option<u32>,
    /// The clock the frames are drawn on.
    bus: BusTime,
    /// The bus time a commit waits for.
    waiting: Option<u32>,
    /// Commits carried out since power-up, modulo 256.
    commits: u8,
    /// `82` reports not answered yet.
    bus_replies: u8,
    /// The accelerometer stream a host asks for with `81`.
    accel: AccelStream<'a>,
}

impl<'a> Device<'a, 22, 1> {
    /// The Base: 22 LEDs in one Light.
    #[allow(clippy::single_range_in_vec_init)] // one Light, which owns LEDs 0..22
    pub fn base(identity: Identity<'a>) -> Self {
        Device {
            unit: Unit::Base,
            lighting: Lighting::new([0..22]),
            identity,
            watch: UsbWatch::new(),
            orientation: None,
            tilt_pending: false,
            tilt_queued_at: None,
            blacked: false,
            drawn: None,
            bus: BusTime::new(),
            waiting: None,
            commits: 0,
            bus_replies: 0,
            accel: AccelStream::new(&[]),
        }
    }
}

impl<'a, const N: usize, const L: usize> Device<'a, N, L> {
    /// The rates the sensor driver can run, in samples a second, in any
    /// order; zeros are ignored. A Base starts with none, and then does not
    /// know the `81` command. Call it before the host's reports arrive: it
    /// starts the stream afresh, off.
    #[must_use]
    pub fn with_accel_rates(mut self, rates: &'a [u16]) -> Self {
        self.accel = AccelStream::new(rates);
        self
    }

    /// The rate the accelerometer stream runs at, while one is on. When it is
    /// `Some`, set the sensor to that rate; when `None`, to the rate the
    /// binary uses for tilt.
    pub fn accel_rate(&self) -> Option<u16> {
        self.accel.rate()
    }

    /// A sample from the accelerometer: `decode_sample`'s output, the same
    /// `[x, y, z]` handed to `Tilt::sample`, 1024 counts per g. Hand in every
    /// new sample, exactly once (on the sensor's new-data signal), never the
    /// same reading twice: a repeat would be numbered as a new sample. The
    /// stream decides whether a sample is wanted.
    pub fn accel_sample(&mut self, xyz: [i16; 3]) {
        self.accel.sample(xyz);
    }

    /// An output report from the host. Never panics.
    pub fn output_report(&mut self, report: &[u8]) -> Result<Applied, Ignored> {
        match parse(self.unit, report)? {
            Command::Refused(byte) => return Ok(Applied::Refused(byte)),
            Command::Accel(request) => {
                // A Base with no rates listed does not know the command.
                return if self.accel.request(request) {
                    Ok(Applied::Accel)
                } else {
                    Err(Ignored::Unknown(0x81))
                };
            }
            Command::BusTime(request) => {
                if let BusTimeRequest::Set(estimate) = request {
                    self.bus.set(estimate);
                    // The grid of frames has moved: draw on the new one at
                    // once, and carry out a commit whose time has now come.
                    self.drawn = None;
                    self.settle(self.last_frame());
                }
                self.bus_replies = self.bus_replies.saturating_add(1);
                return Ok(Applied::BusTime);
            }
            Command::Timeline {
                slot,
                period,
                keyframes,
            } => {
                let timeline = if keyframes.is_empty() {
                    None
                } else {
                    let mut keys = [Keyframe::default(); MAX_KEYFRAMES];
                    let n = keyframes.len().min(MAX_KEYFRAMES);
                    for (key, k) in keys.iter_mut().zip(keyframes.iter()) {
                        *key = Keyframe {
                            at: k.at,
                            colour: Rgb {
                                r: k.rgb[0],
                                g: k.rgb[1],
                                b: k.rgb[2],
                            },
                            fade: k.fade,
                        };
                    }
                    // The parser has checked the rules; should the two ever
                    // disagree, the report is dropped, not half applied.
                    Some(Timeline::new(period, &keys[..n]).ok_or(Ignored::BadTimeline)?)
                };
                self.lighting.stage_timeline(slot, timeline);
            }
            Command::Source {
                first,
                count,
                source,
            } => match source {
                LedSource::Effect => self.lighting.stage_effect(first, count),
                LedSource::Timeline {
                    slot,
                    start,
                    phases,
                } => {
                    let mut buf = [0u16; MAX_LEDS_PER_SOURCE];
                    let n = count.min(MAX_LEDS_PER_SOURCE);
                    for (p, phase) in buf.iter_mut().zip(phases.iter()) {
                        *p = phase;
                    }
                    self.lighting.stage_playing(first, slot, start, &buf[..n]);
                }
            },
            Command::Commit(commit) => match commit {
                Commit::At(at) => {
                    self.waiting = Some(at);
                    self.settle(self.last_frame());
                }
                Commit::Now => self.commit(),
                Commit::Forget => {
                    self.waiting = None;
                    self.lighting.forget();
                }
            },
            Command::Effect { lights, effect } => {
                self.each_light(lights, |l, i| l.set_effect(i, effect))
            }
            Command::Colour { lights, rgb } => {
                let colour = Rgb {
                    r: rgb[0],
                    g: rgb[1],
                    b: rgb[2],
                };
                self.each_light(lights, |l, i| l.set_colour(i, colour));
            }
            Command::Brightness { lights, level } => {
                self.each_light(lights, |l, i| l.set_brightness(i, level))
            }
            Command::EffectSpeed { speed } => self.lighting.set_speed(speed),
            Command::Leds { first, rgb, hold } => {
                let mut leds = [Rgb::default(); MAX_LEDS_PER_REPORT];
                let mut n = 0;
                for (slot, c) in leds.iter_mut().zip(rgb.as_chunks::<3>().0) {
                    *slot = Rgb {
                        r: c[0],
                        g: c[1],
                        b: c[2],
                    };
                    n += 1;
                }
                self.lighting.stream(first, &leds[..n], hold);
            }
        }
        Ok(Applied::Lighting)
    }

    /// Runs `f` on the one Light named, or on every Light.
    fn each_light(&mut self, lights: Lights, mut f: impl FnMut(&mut Lighting<N, L>, usize)) {
        match lights {
            Lights::One(i) => f(&mut self.lighting, i),
            Lights::All => {
                for i in 0..L {
                    f(&mut self.lighting, i);
                }
            }
        }
    }

    /// The reply to a feature GET of `id`. GET `34` carries each Light's
    /// Effect as last set, also when LEDs of it are on a stream or a timeline
    /// (no report of `docs/per-led.md` changes a Light's Effect).
    pub fn feature(&self, id: u8) -> [u8; FEATURE_LEN] {
        let mut brightness = [0u8; L];
        let mut effects = [Effect::Off; L];
        for i in 0..L {
            brightness[i] = self.lighting.brightness(i);
            effects[i] = self.lighting.effect(i);
        }
        let state = State {
            loader: self.identity.loader,
            backup: self.identity.backup,
            crc: self.identity.crc,
            serial: self.identity.serial,
            device_info: self.identity.device_info,
            brightness: &brightness,
            effects: &effects,
            fader_positions: &[],
            orientation: self.orientation.map_or(0, Orientation::wire),
            config: self.identity.config,
        };
        get_reply(self.unit, id, &state)
    }

    /// A start-of-frame packet was seen at `now_ms`, and the chip's frame
    /// number register reads `frame` (its low 11 bits are looked at). Call it
    /// once for each packet, never with a time already handed in (see
    /// `UsbWatch::sof`).
    pub fn sof(&mut self, now_ms: u32, frame: u16) {
        self.watch.sof(now_ms);
        self.bus.sof(now_ms, frame);
    }

    /// The USB bus was reset: bus time is not set any more.
    pub fn bus_reset(&mut self) {
        self.bus.reset();
    }

    /// The bus time of the last frame: bus time at the last packet, rounded
    /// down to a frame, or the frame last drawn when that is later (packets
    /// were lost, and the unit's own timer drew on).
    fn last_frame(&self) -> u32 {
        let bus = self.bus.at_sof();
        let due = bus - bus % FRAME_MS;
        match self.drawn {
            Some(drawn) if drawn.wrapping_sub(due) as i32 > 0 => drawn,
            _ => due,
        }
    }

    /// Carries out a waiting commit whose time has come by the frame at bus
    /// time `frame`, judged as a signed 32-bit difference.
    fn settle(&mut self, frame: u32) {
        if self
            .waiting
            .is_some_and(|at| frame.wrapping_sub(at) as i32 >= 0)
        {
            self.commit();
        }
    }

    /// Makes what is staged live; a commit that waited is done with.
    fn commit(&mut self) {
        self.lighting.commit();
        self.waiting = None;
        self.commits = self.commits.wrapping_add(1);
    }

    /// The settled orientation (Base). Queues a tilt report when it differs
    /// from the last one set.
    pub fn set_orientation(&mut self, orientation: Orientation) {
        if self.unit != Unit::Base || self.orientation == Some(orientation) {
            return;
        }
        self.orientation = Some(orientation);
        self.tilt_pending = true;
    }

    /// The next input report to send, if any. Each is handed out once. A
    /// reply to an `82` goes first, built now, so it says what bus time is
    /// when it is taken; then a waiting tilt report; a stream report only
    /// when neither waits.
    pub fn input_report(&mut self) -> Option<[u8; REPORT_LEN]> {
        if self.bus_replies > 0 {
            self.bus_replies -= 1;
            return Some(bus_time_report(BusTimeReply {
                set: self.bus.is_set(),
                waiting: self.waiting.is_some(),
                time: self.bus.at_sof(),
                commits: self.commits,
            }));
        }
        if self.tilt_pending {
            self.tilt_pending = false;
            if let Some(o) = self.orientation {
                return Some(tilt_report(o.wire()));
            }
        }
        self.accel.report()
    }

    /// Call often (every millisecond is fine). Says what to do with the
    /// strip, and fills `frame` when the answer is not Hold. Also queues the
    /// repeated tilt report, carries out a commit whose time has come, and
    /// ends the accelerometer stream and drops unanswered `82`s when the host
    /// is gone.
    ///
    /// A frame is drawn for every bus time divisible by `FRAME_MS`, and that
    /// bus time is the time given to everything in it. Between packets bus
    /// time is carried by `now_ms`, so a frame is drawn on time when a
    /// packet is lost.
    pub fn poll(&mut self, now_ms: u32, frame: &mut [Rgb; N]) -> Leds {
        self.bus.expire(now_ms);
        match self.watch.link(now_ms) {
            Link::Down => {
                self.tilt_queued_at = None;
                self.accel.stop();
                self.bus_replies = 0;
                if self.blacked {
                    Leds::Hold
                } else {
                    frame.fill(Rgb::default());
                    self.blacked = true;
                    Leds::Black
                }
            }
            Link::Up => {
                self.queue_tilt(now_ms);
                let bus = self.bus.now(now_ms);
                let at = bus - bus % FRAME_MS;
                // Only a later frame is due: a clock read a moment early
                // must not draw the frame before again.
                let due = self
                    .drawn
                    .is_none_or(|drawn| at.wrapping_sub(drawn) as i32 > 0);
                if self.blacked || due {
                    self.settle(at);
                    self.lighting.render(at, frame);
                    self.blacked = false;
                    self.drawn = Some(at);
                    Leds::Draw
                } else {
                    Leds::Hold
                }
            }
        }
    }

    /// While the link is Up and an orientation is held: queues a tilt report
    /// at once after the link came Up, then every `TILT_REPEAT_MS`. It also
    /// queues at once on the first Up poll after the first orientation arrives
    /// in mid-session, so a host can see two identical reports one poll apart
    /// (harmless).
    fn queue_tilt(&mut self, now_ms: u32) {
        if self.orientation.is_none() {
            return;
        }
        let due = self
            .tilt_queued_at
            .is_none_or(|at| now_ms.wrapping_sub(at) >= TILT_REPEAT_MS);
        if due {
            self.tilt_pending = true;
            self.tilt_queued_at = Some(now_ms);
        }
    }
}
