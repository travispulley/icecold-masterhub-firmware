//! The USB identity of the Base, Fader, Knob and Roller: vendor and product ids,
//! strings, the fields of the device, configuration and HID descriptors,
//! endpoints, and the HID report descriptor each unit declares.
//!
//! The identity is the vendor's on purpose, so that hosts written for the
//! vendor firmware find the units. The version string (see [`crate::VERSION`])
//! is what tells the firmwares apart.
//!
//! The fields every plain HID device has are not constants here: device
//! class, subclass and protocol 0; one configuration holding one interface,
//! interface 0, of class 3 (HID), subclass 0 and protocol 0, with the two
//! endpoints below; one report descriptor in the HID descriptor. The
//! serial-number string is not here either: it is the unit's own serial, read
//! from its flash.

use crate::Unit;

/// USB vendor id of every unit.
pub const VENDOR_ID: u16 = 0x2516;
/// Manufacturer string of every unit.
pub const MANUFACTURER: &str = "COOLER MASTER";

/// USB version in the device descriptor: 1.10, in BCD.
pub const USB_VERSION_BCD: u16 = 0x0110;
/// Device version (`bcdDevice`) in the device descriptor: 0.00. The vendor
/// units report 0 here, so this field does not tell the firmwares apart; the
/// version string in GET `2e` does.
pub const DEVICE_VERSION_BCD: u16 = 0x0000;
/// Packet size of the control endpoint (endpoint 0), in bytes.
pub const EP0_SIZE: u8 = 8;
/// Attributes of the one configuration: bus powered, no remote wakeup.
pub const CONFIG_ATTRIBUTES: u8 = 0x80;
/// HID version in the HID descriptor: 1.10, in BCD.
pub const HID_VERSION_BCD: u16 = 0x0110;
/// Country code in the HID descriptor: 0, none.
pub const HID_COUNTRY: u8 = 0;
/// String index of the manufacturer string (`MANUFACTURER`).
pub const STRING_MANUFACTURER: u8 = 1;
/// String index of the product string (`product`).
pub const STRING_PRODUCT: u8 = 2;
/// String index of the serial-number string: the unit's own serial, the
/// same text GET `30` carries.
pub const STRING_SERIAL: u8 = 3;

/// USB product id of a unit: `01f6` for the Base, `0200` for the Fader,
/// `0202` for the Knob and `0204` for the Roller.
pub const fn product_id(unit: Unit) -> u16 {
    match unit {
        Unit::Base => 0x01f6,
        Unit::Fader => 0x0200,
        Unit::Knob => 0x0202,
        Unit::Roller => 0x0204,
    }
}

/// Product string of a unit.
pub const fn product(unit: Unit) -> &'static str {
    match unit {
        Unit::Base => "Base, 4x6",
        Unit::Fader => "5xFader, 4x2",
        Unit::Knob => "3xKnob, 2x2",
        Unit::Roller => "2xRoller, 4x1",
    }
}

/// Address of the interrupt IN endpoint (device to host).
pub const EP_IN: u8 = 0x81;
/// Address of the interrupt OUT endpoint (host to device).
pub const EP_OUT: u8 = 0x02;
/// Packet size of both endpoints, in bytes.
pub const EP_SIZE: u16 = 64;
/// Polling interval of both endpoints, in milliseconds (full speed).
pub const EP_INTERVAL_MS: u8 = 3;
/// Power the units declare they draw, in milliamperes.
pub const MAX_POWER_MA: u16 = 100;

/// Longest HID report descriptor of the four units.
pub const HID_REPORT_DESCRIPTOR_MAX: usize = 256;

/// Report id of the output report.
const OUTPUT_ID: u8 = 0x02;
/// Report id of the input report.
const INPUT_ID: u8 = 0x01;
/// Data bytes of an output or input report, after its report id.
const REPORT_COUNT: u16 = 63;
/// Data bytes of a feature report, after its report id.
const FEATURE_COUNT: u16 = 31;

/// Feature report ids every unit declares, in order, up to `31`.
const COMMON_FEATURES: [u8; 6] = [0x03, 0x2d, 0x2e, 0x2f, 0x30, 0x31];

/// Feature report ids after the common ones: the brightness `32` and the
/// Effects `34` of the units that have Lights, the Fader's `33`, the Base's
/// tilt state `35`, and the config info `36` of all. The Roller has no Lights
/// and declares only `36`.
const fn tail_features(unit: Unit) -> &'static [u8] {
    match unit {
        Unit::Base => &[0x32, 0x34, 0x35, 0x36],
        Unit::Fader => &[0x32, 0x33, 0x34, 0x36],
        Unit::Knob => &[0x32, 0x34, 0x36],
        Unit::Roller => &[0x36],
    }
}

/// Main item prefixes with a one-byte value.
const OUTPUT_ITEM: u8 = 0x91;
const INPUT_ITEM: u8 = 0x81;
const FEATURE_ITEM: u8 = 0xb1;
/// Value of an Output or Input item: data, variable, absolute.
const DATA_VARIABLE: u8 = 0x02;
/// Value of a Feature item as the units declare it: data, array, relative.
const FEATURE_VALUE: u8 = 0x04;

/// Writes bytes into the start of a buffer; bytes past the end are dropped
/// (which cannot happen for the four units, whose descriptors fit).
struct Writer<'a> {
    out: &'a mut [u8; HID_REPORT_DESCRIPTOR_MAX],
    len: usize,
}

impl Writer<'_> {
    fn put(&mut self, bytes: &[u8]) {
        for &b in bytes {
            if let Some(slot) = self.out.get_mut(self.len) {
                *slot = b;
                self.len += 1;
            }
        }
    }

    /// One entry: a vendor usage, values 0 to 255 in 8 bits, `count` of them,
    /// the report id, and the main item that says what kind of report it is.
    fn entry(&mut self, id: u8, count: u16, item: u8, value: u8) {
        let [lo, hi] = count.to_le_bytes();
        self.put(&[
            0x0a, 0x00, 0xff, // usage ff00
            0x15, 0x00, // logical minimum 0
            0x26, 0xff, 0x00, // logical maximum 255
            0x75, 0x08, // report size 8 bits
            // The count is deliberately a two-byte item: it is what the units declare.
            0x96, lo, hi, // report count
            0x85, id, // report id
            item, value, // output, input or feature
        ]);
    }
}

/// Writes the unit's HID report descriptor into `out` and returns its length.
///
/// The descriptor is one application collection (usage page `0c`, usage `01`)
/// holding one entry per report: the output report `02`, the input report `01`
/// (63 data bytes each) and the unit's feature reports (31 data bytes each).
/// Bytes of `out` from the returned length on are not touched.
pub fn hid_report_descriptor(unit: Unit, out: &mut [u8; HID_REPORT_DESCRIPTOR_MAX]) -> usize {
    let mut w = Writer { out, len: 0 };
    w.put(&[0x05, 0x0c, 0x09, 0x01, 0xa1, 0x01]);
    w.entry(OUTPUT_ID, REPORT_COUNT, OUTPUT_ITEM, DATA_VARIABLE);
    w.entry(INPUT_ID, REPORT_COUNT, INPUT_ITEM, DATA_VARIABLE);
    for &id in COMMON_FEATURES.iter().chain(tail_features(unit)) {
        w.entry(id, FEATURE_COUNT, FEATURE_ITEM, FEATURE_VALUE);
    }
    w.put(&[0xc0]);
    w.len
}
