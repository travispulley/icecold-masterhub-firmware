//! The MasterHub Base's behaviour without the chip: what it does with the
//! reports it receives, the frames it draws and the replies it sends, as plain
//! functions of the time and the bytes, so a PC can test all of it.
//!
//! `Device` is one Base: output reports in, feature replies, input reports and
//! LED frames out. `Tilt` decides which way round the Base stands from the
//! sensor's samples, and `UsbWatch` notices a silent host. A firmware binary
//! calls `sof` once for each start-of-frame packet and everything else from
//! its main loop (`poll`, then `encode` and send on `Draw` or `Black`, and
//! `input_report` when the IN endpoint is free); `docs/core.md` lists the
//! calls, where `sof` may run, and what is not here yet. `AccelStream`, which
//! `Device` holds, queues the accelerometer samples a host asks for with the
//! `81` command.
//!
//! `RollerDevice` is one Roller Module: it decodes the two encoders' pins
//! (`Quadrature`, `Rollers`) into turn reports and refuses the vendor service
//! commands. A binary hands it the pins' levels on every edge and calls `sof`,
//! `poll` and `input_report` as on the Base.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

mod accel;
mod bus_time;
mod device;
mod roller;
mod tilt;
mod usb_watch;

pub use accel::AccelStream;
pub use bus_time::{BusTime, BUS_TRUST_MS};
pub use device::{Applied, Device, Identity, Leds, FRAME_MS, TILT_REPEAT_MS};
pub use roller::{Lead, Quadrature, RollerDevice, Rollers, ROLL_BACKLOG, ROLL_STALE_MS};
pub use tilt::{decode_sample, Orientation, Tilt, TiltConfig};
pub use usb_watch::{Link, UsbWatch, USB_SILENCE_MS};
