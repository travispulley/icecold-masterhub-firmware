//! USB HID reports for the Cooler Master MasterHub Base, Fader, Knob and
//! Roller (unofficial): parse what the host sends, build what the device replies.
//!
//! Nothing here touches hardware; the crate has no dependencies and does not
//! allocate.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

mod per_led;
pub mod usb;

pub use per_led::{
    bus_time_report, BusTimeReply, BusTimeRequest, Commit, Keyframe, Keyframes, LedSource, Phases,
    MAX_KEYFRAMES, MAX_LEDS_PER_SOURCE, PER_LED_VERSION, TIMELINE_SLOTS,
};

/// Length of the input 1 and output 2 reports on every unit.
pub const REPORT_LEN: usize = 64;
/// Length of a feature report.
pub const FEATURE_LEN: usize = 32;
/// Most LEDs one report of streamed colours (`80`) can carry.
pub const MAX_LEDS_PER_REPORT: usize = 20;
/// Version string reported to a host. A first digit of 9 marks open firmware.
pub const VERSION: &[u8; 11] = b"90.00.01.00";

const REPORT_ID_OUTPUT: u8 = 0x02;
const REPORT_ID_INPUT: u8 = 0x01;
const ALL_LIGHTS: u8 = 0xff;
const MAX_SERIAL: usize = 29;

/// A unit that receives these reports: the Base or one of the Modules.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit {
    /// The Base, the unit a host plugs into.
    Base,
    /// The Fader Module: five Lights and 40 LEDs, and five fader positions.
    Fader,
    /// The Knob Module: three Lights and 9 LEDs.
    Knob,
    /// The Roller Module: two rollers, no Lights and no LEDs.
    Roller,
}

impl Unit {
    /// The byte a host puts in a report to address this unit, or `None` for
    /// the Roller, which has no Lighting and so is never addressed.
    pub const fn target(self) -> Option<u8> {
        match self {
            Unit::Base => Some(0x00),
            Unit::Fader => Some(0x01),
            Unit::Knob => Some(0x02),
            Unit::Roller => None,
        }
    }

    /// How many Lights this unit has.
    pub const fn lights(self) -> usize {
        match self {
            Unit::Base => 1,
            Unit::Fader => 5,
            Unit::Knob => 3,
            Unit::Roller => 0,
        }
    }

    /// How many LEDs this unit has.
    pub const fn leds(self) -> usize {
        match self {
            Unit::Base => 22,
            Unit::Fader => 40,
            Unit::Knob => 9,
            Unit::Roller => 0,
        }
    }
}

/// What a Light does over time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Effect {
    /// Dark.
    Off = 0,
    /// The Light's colour, steady.
    Static,
    /// The colour fading in and out.
    Breathing,
    /// The colour on for the first half of each period, dark for the second.
    Strobe,
    /// As Strobe, with a shorter period.
    Spring,
    /// Steps through a fixed list of colours, one a period.
    Cycling,
    /// A pseudo-random pick from the same list, never the same twice running.
    Random,
    /// Every LED the same hue, the hue going round the colour wheel.
    Wave,
    /// Every third LED shows the colour, the pattern moving one LED a period.
    Water,
    /// The whole colour wheel spread along the Light, turning once a period.
    Rainbow,
}

impl TryFrom<u8> for Effect {
    type Error = ();

    fn try_from(byte: u8) -> Result<Self, ()> {
        Ok(match byte {
            0 => Effect::Off,
            1 => Effect::Static,
            2 => Effect::Breathing,
            3 => Effect::Strobe,
            4 => Effect::Spring,
            5 => Effect::Cycling,
            6 => Effect::Random,
            7 => Effect::Wave,
            8 => Effect::Water,
            9 => Effect::Rainbow,
            _ => return Err(()),
        })
    }
}

/// One Light by index, or every Light of the unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lights {
    /// The Light at this index, counted from 0.
    One(usize),
    /// Every Light of the unit.
    All,
}

/// How many accelerometer samples one input report `81` carries at most.
pub const ACCEL_SAMPLES_PER_REPORT: usize = 9;

/// What a host asked of the accelerometer stream (`81`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccelRequest {
    /// Stop the stream.
    Stop,
    /// Start the stream at `rate` samples a second. A rate of 0 is passed on
    /// as it is; the caller decides what it means.
    Stream {
        /// Samples a second, as the host sent it.
        rate: u16,
    },
    /// Send one sample, outside any stream.
    Once,
}

/// A command a host sent to one unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command<'a> {
    /// Set the Effect of some Lights (`2c`).
    Effect {
        /// Which Lights.
        lights: Lights,
        /// The new Effect.
        effect: Effect,
    },
    /// Set the colour of some Lights (`2d`).
    Colour {
        /// Which Lights.
        lights: Lights,
        /// Red, green and blue, 0 to 255 each.
        rgb: [u8; 3],
    },
    /// `level` is 0..=100; 0 means dark.
    Brightness {
        /// Which Lights.
        lights: Lights,
        /// The new level.
        level: u8,
    },
    /// `speed` is 0..=100.
    EffectSpeed {
        /// The new speed, shared by all Lights of the unit.
        speed: u8,
    },
    /// Streamed colours (`80`). `rgb.len()` is 3 times the number of LEDs
    /// written.
    Leds {
        /// Index of the first LED written, counted from 0.
        first: usize,
        /// Red, green and blue bytes, three for each LED, in LED order.
        rgb: &'a [u8],
        /// Keep the colours and show them with the next `80` that does not
        /// say hold (bit 7 of the count byte).
        hold: bool,
    },
    /// Ask or set bus time (`82`).
    BusTime(BusTimeRequest),
    /// Define the timeline of a slot, staged (`83`). A period of 0, which
    /// comes with no keyframes, empties the slot.
    Timeline {
        /// The slot, 0 to 15.
        slot: usize,
        /// The length of the loop in milliseconds.
        period: u16,
        /// Its keyframes, already checked against the contract's rules.
        keyframes: Keyframes<'a>,
    },
    /// Give LEDs a source, staged (`84`).
    Source {
        /// Index of the first LED, counted from 0.
        first: usize,
        /// How many LEDs, 1 or more; the range ends within the unit's LEDs.
        count: usize,
        /// What they take their colour from.
        source: LedSource<'a>,
    },
    /// Make what is staged live, or drop it (`85`).
    Commit(Commit),
    /// Start, stop or sample the accelerometer stream (`81`, Base only).
    Accel(AccelRequest),
    /// A vendor service command this firmware does not carry out, by its byte.
    Refused(u8),
}

/// Why a report was dropped.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ignored {
    /// The report is shorter than its header or its command needs.
    TooShort,
    /// The first byte is not the output report id.
    NotOutput,
    /// The target byte names a different unit.
    OtherTarget,
    /// The Light index is past the unit's last Light and is not all Lights.
    BadIndex,
    /// The Effect byte is not one of the ten Effects.
    BadEffect,
    /// The LED count is zero or too big, or the range runs past the unit's last LED.
    BadLedRange,
    /// The mode byte of an `81`, `82` or `85` report is not one of its modes.
    BadMode,
    /// The timeline slot of an `83` or `84` report is past the last slot.
    BadSlot,
    /// An `83` report breaks a rule for timelines: the number of keyframes,
    /// a keyframe at or past the period or not after the one before it, or
    /// a flag bit that must be 0.
    BadTimeline,
    /// The source byte of an `84` report is not one of its sources.
    BadSource,
    /// The command byte is not one this crate knows.
    Unknown(u8),
}

/// Parse an output report addressed to `unit`.
///
/// Checks run in this order: length for the header, report id, command known,
/// length for that command, target, then Light index or LED range. For `80`
/// the LED count is checked before the length.
///
/// The Roller has no Lighting: once the report id is right, every command
/// byte but the seven service commands is unknown whatever follows it, and the
/// service commands are refused.
///
/// For `81`, on a unit other than the Base the command is unknown, whatever
/// follows. On the Base: fewer than 3 bytes is `TooShort`, a mode other than
/// 0, 1 or 2 is `BadMode`, and mode 1 with fewer than 5 bytes is `TooShort`.
///
/// For `80`, bit 7 of the count byte is the hold bit and the other seven are
/// the count. `82` to `85` are the reports of every LED its own
/// (`docs/per-led.md`): a report too short for its fields is `TooShort`, and
/// bytes after the last field are not looked at. For `83` the slot is checked
/// first, then the number of keyframes against the period, the length, and
/// each keyframe. For `84` a count of 0 is a bad range; then the source byte
/// is read, and for a timeline the count (27 at most), the length and the
/// slot; the range is checked last.
pub fn parse(unit: Unit, report: &[u8]) -> Result<Command<'_>, Ignored> {
    if report.len() < 2 {
        return Err(Ignored::TooShort);
    }
    if report[0] != REPORT_ID_OUTPUT {
        return Err(Ignored::NotOutput);
    }
    let cmd = report[1];
    if unit == Unit::Roller {
        return match cmd {
            0x2a | 0x2b | 0x31 | 0x32 | 0x33 | 0x49 | 0x4a => Ok(Command::Refused(cmd)),
            _ => Err(Ignored::Unknown(cmd)),
        };
    }
    match cmd {
        0x2c..=0x2e => {
            let needed = match cmd {
                0x2c | 0x2e => 5,
                _ => 7,
            };
            if report.len() < needed {
                return Err(Ignored::TooShort);
            }
            if Some(report[2]) != unit.target() {
                return Err(Ignored::OtherTarget);
            }
            let lights = match report[3] {
                ALL_LIGHTS => Lights::All,
                i if usize::from(i) < unit.lights() => Lights::One(usize::from(i)),
                _ => return Err(Ignored::BadIndex),
            };
            match cmd {
                0x2c => {
                    let effect = Effect::try_from(report[4]).map_err(|()| Ignored::BadEffect)?;
                    Ok(Command::Effect { lights, effect })
                }
                0x2d => Ok(Command::Colour {
                    lights,
                    rgb: [report[4], report[5], report[6]],
                }),
                _ => Ok(Command::Brightness {
                    lights,
                    level: report[4].min(100),
                }),
            }
        }
        0x30 => effect_speed(report),
        0x2f if unit != Unit::Base => effect_speed(report),
        0x2a | 0x2b | 0x2f | 0x31 | 0x32 | 0x33 | 0x49 | 0x4a => Ok(Command::Refused(cmd)),
        0x80 => {
            if report.len() < 4 {
                return Err(Ignored::TooShort);
            }
            let first = usize::from(report[2]);
            let hold = report[3] & 0x80 != 0;
            let count = usize::from(report[3] & 0x7f);
            if count == 0 || count > MAX_LEDS_PER_REPORT {
                return Err(Ignored::BadLedRange);
            }
            let end = 4 + 3 * count;
            if report.len() < end {
                return Err(Ignored::TooShort);
            }
            if first + count > unit.leds() {
                return Err(Ignored::BadLedRange);
            }
            Ok(Command::Leds {
                first,
                rgb: &report[4..end],
                hold,
            })
        }
        0x82 => per_led::bus_time(report),
        0x83 => per_led::timeline(report),
        0x84 => per_led::source(unit, report),
        0x85 => per_led::commit(report),
        0x81 if unit == Unit::Base => {
            if report.len() < 3 {
                return Err(Ignored::TooShort);
            }
            match report[2] {
                0 => Ok(Command::Accel(AccelRequest::Stop)),
                1 => {
                    if report.len() < 5 {
                        return Err(Ignored::TooShort);
                    }
                    Ok(Command::Accel(AccelRequest::Stream {
                        rate: u16::from_le_bytes([report[3], report[4]]),
                    }))
                }
                2 => Ok(Command::Accel(AccelRequest::Once)),
                _ => Err(Ignored::BadMode),
            }
        }
        _ => Err(Ignored::Unknown(cmd)),
    }
}

fn effect_speed(report: &[u8]) -> Result<Command<'_>, Ignored> {
    match report.get(2) {
        Some(&speed) => Ok(Command::EffectSpeed {
            speed: speed.min(100),
        }),
        None => Err(Ignored::TooShort),
    }
}

/// Bytes in the version string of a firmware image.
pub const VERSION_LEN: usize = 11;
/// Bytes of config info a `36` reply carries.
pub const CONFIG_INFO_LEN: usize = 16;
/// The device info byte (`31`): 20, the value recorded on a Base, a Fader and
/// a Knob, all three with 20-character serials.
pub const DEVICE_INFO_DEFAULT: u8 = 20;

/// The checksum and version of a firmware image that sits in flash: the
/// loader, or the backup copy of the application. The crate cannot read flash,
/// so the caller supplies both.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Image<'a> {
    /// The 4 checksum bytes, in the order they go on the wire.
    pub crc: [u8; 4],
    /// At most 11 bytes; any more are cut, and fewer are zero padded.
    pub version: &'a [u8],
}

/// What the device knows about itself, for the GET replies. The caller keeps
/// it current; `get_reply` only reads it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct State<'a> {
    /// The loader (`2d`).
    pub loader: Image<'a>,
    /// The backup copy of the application (`2f`).
    pub backup: Image<'a>,
    /// The checksum of the running application (`2e`). Its version is
    /// [`VERSION`].
    pub crc: [u8; 4],
    /// The serial (`30`). At most 29 bytes; any more are cut.
    pub serial: &'a [u8],
    /// The device info byte (`31`). Its meaning is not known.
    pub device_info: u8,
    /// One level per Light, 0 to 100 (`32`). Levels over 100 read as 100,
    /// missing levels as 0, extra levels are ignored.
    pub brightness: &'a [u8],
    /// The current Effect of each Light (`34`). Missing ones read as off.
    pub effects: &'a [Effect],
    /// The five Fader positions (`33`, Fader only). Missing ones read as 0.
    pub fader_positions: &'a [u8],
    /// The Base's tilt state (`35`, Base only): the byte of the tilt report.
    pub orientation: u8,
    /// The config info (`36`): at most 16 bytes, any more are cut, fewer are
    /// zero padded. Their meaning is not known.
    pub config: &'a [u8],
}

impl Default for State<'_> {
    fn default() -> Self {
        State {
            loader: Image::default(),
            backup: Image::default(),
            crc: [0; 4],
            serial: &[],
            device_info: DEVICE_INFO_DEFAULT,
            brightness: &[],
            effects: &[],
            fader_positions: &[],
            orientation: 0,
            config: &[],
        }
    }
}

/// Fill `out[2..]` with the firmware reply layout: the payload length 15, the
/// checksum, then the version zero padded to 11 bytes.
fn firmware_reply(out: &mut [u8; FEATURE_LEN], crc: [u8; 4], version: &[u8]) {
    let version = &version[..version.len().min(VERSION_LEN)];
    out[1] = (4 + VERSION_LEN) as u8;
    out[2..6].copy_from_slice(&crc);
    out[6..6 + version.len()].copy_from_slice(version);
}

/// Build the reply to a GET of feature report `id`, in the vendor firmware's
/// layout, for `unit`.
///
/// Every id from `2d` to `36` has its own layout (see `docs/protocol.md`). Any
/// other id gets the id and zeros, as does `33` on every unit but the Fader and
/// `35` on every unit but the Base, which have nothing to report there. The
/// Roller has no Lights, so its `32` and `34` carry a count of 0. No
/// input can make this panic: slices are cut to the size the reply has room
/// for.
pub fn get_reply(unit: Unit, id: u8, state: &State) -> [u8; FEATURE_LEN] {
    let mut out = [0u8; FEATURE_LEN];
    out[0] = id;
    let lights = unit.lights();
    match id {
        0x2d => firmware_reply(&mut out, state.loader.crc, state.loader.version),
        0x2e => firmware_reply(&mut out, state.crc, VERSION),
        0x2f => firmware_reply(&mut out, state.backup.crc, state.backup.version),
        0x30 => {
            let serial = &state.serial[..state.serial.len().min(MAX_SERIAL)];
            out[1] = serial.len() as u8;
            out[2..2 + serial.len()].copy_from_slice(serial);
        }
        0x31 => out[1] = state.device_info,
        0x32 => {
            out[1] = lights as u8;
            for (slot, level) in out[2..2 + lights].iter_mut().zip(state.brightness) {
                *slot = (*level).min(100);
            }
        }
        0x33 if unit == Unit::Fader => {
            out[1] = lights as u8;
            for (slot, pos) in out[2..2 + lights].iter_mut().zip(state.fader_positions) {
                *slot = *pos;
            }
        }
        0x34 => {
            out[1] = lights as u8;
            for (slot, effect) in out[2..2 + lights].iter_mut().zip(state.effects) {
                *slot = *effect as u8;
            }
        }
        0x35 if unit == Unit::Base => out[2] = state.orientation,
        0x36 => {
            let config = &state.config[..state.config.len().min(CONFIG_INFO_LEN)];
            out[1] = CONFIG_INFO_LEN as u8;
            out[2..2 + config.len()].copy_from_slice(config);
        }
        _ => {}
    }
    out
}

/// The input report that carries a tilt `state`: report id, `2b`, the
/// payload length 1 as two little-endian bytes, then `state`.
pub fn tilt_report(state: u8) -> [u8; REPORT_LEN] {
    let mut out = [0u8; REPORT_LEN];
    out[0] = REPORT_ID_INPUT;
    out[1] = 0x2b;
    out[2] = 0x01;
    out[4] = state;
    out
}

/// The input report that carries accelerometer samples: report id, `81`, the
/// payload length `5 + 6 * n` as two little-endian bytes, `first` and `rate`
/// as little-endian `u16`s, the count `n`, then each sample as x, y, z in
/// signed little-endian 16 bits. `n` is `samples.len()` capped at
/// [`ACCEL_SAMPLES_PER_REPORT`]; samples past that are left out.
pub fn accel_report(first: u16, rate: u16, samples: &[[i16; 3]]) -> [u8; REPORT_LEN] {
    let mut out = [0u8; REPORT_LEN];
    let n = samples.len().min(ACCEL_SAMPLES_PER_REPORT);
    out[0] = REPORT_ID_INPUT;
    out[1] = 0x81;
    out[2..4].copy_from_slice(&((5 + 6 * n) as u16).to_le_bytes());
    out[4..6].copy_from_slice(&first.to_le_bytes());
    out[6..8].copy_from_slice(&rate.to_le_bytes());
    out[8] = n as u8;
    for (slot, sample) in out[9..9 + 6 * n]
        .as_chunks_mut::<6>()
        .0
        .iter_mut()
        .zip(samples)
    {
        for (bytes, v) in slot.as_chunks_mut::<2>().0.iter_mut().zip(sample) {
            *bytes = v.to_le_bytes();
        }
    }
    out
}

/// How many rollers the Roller has.
pub const ROLLERS: usize = 2;

/// What one roller did, in the words of the Vendor app.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Roll {
    /// The roller did not move.
    Still,
    /// One step, the Vendor app's "up": the roller's top pushed away from a
    /// person at the Roller's bottom edge. Seen on the device for the left
    /// roller, as `docs/protocol.md` records.
    Up,
    /// One step, the Vendor app's "down": the roller's top pushed toward that
    /// person.
    Down,
}

impl Roll {
    /// The byte a turn report carries for this: `ff` for `Still`, `00` for
    /// `Up` and `01` for `Down`.
    pub const fn wire(self) -> u8 {
        match self {
            Roll::Still => 0xff,
            Roll::Up => 0x00,
            Roll::Down => 0x01,
        }
    }
}

/// The input report that carries a turn of the rollers: report id, `2a`, the
/// payload length 4 as two little-endian bytes, `01` ("roller turn"), the
/// number of rollers, then one byte for each roller (see [`Roll::wire`]).
pub fn roller_report(rolls: [Roll; ROLLERS]) -> [u8; REPORT_LEN] {
    let mut out = [0u8; REPORT_LEN];
    out[0] = REPORT_ID_INPUT;
    out[1] = 0x2a;
    out[2] = 0x04;
    out[4] = 0x01;
    out[5] = ROLLERS as u8;
    for (slot, roll) in out[6..6 + ROLLERS].iter_mut().zip(rolls) {
        *slot = roll.wire();
    }
    out
}
