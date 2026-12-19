//! The USB identity: ids, strings, endpoints, and the HID report descriptor
//! each unit declares, read back item by item.

use mh_protocol::usb::*;
use mh_protocol::Unit;

const UNITS: [Unit; 3] = [Unit::Base, Unit::Fader, Unit::Knob];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Input,
    Output,
    Feature,
}

/// Reads a report descriptor item by item and collects one
/// `(kind, report id, count)` for every Input, Output and Feature item, using
/// the report id and report count that were set before it. Also returns how
/// many collections were opened and closed and the deepest nesting.
struct Walk {
    reports: Vec<(Kind, u8, u32)>,
    opened: usize,
    closed: usize,
    max_depth: usize,
}

fn walk(descriptor: &[u8]) -> Walk {
    let mut w = Walk {
        reports: Vec::new(),
        opened: 0,
        closed: 0,
        max_depth: 0,
    };
    let (mut id, mut count) = (0u8, 0u32);
    let mut depth = 0usize;
    let mut i = 0;
    while i < descriptor.len() {
        let prefix = descriptor[i];
        assert_ne!(prefix, 0xfe, "no long items expected");
        let size = match prefix & 3 {
            3 => 4,
            n => n as usize,
        };
        let data = &descriptor[i + 1..i + 1 + size];
        let value = data
            .iter()
            .rev()
            .fold(0u32, |acc, &b| (acc << 8) | u32::from(b));
        match prefix & !3 {
            0x84 => id = value as u8,
            0x94 => count = value,
            0x80 => w.reports.push((Kind::Input, id, count)),
            0x90 => w.reports.push((Kind::Output, id, count)),
            0xb0 => w.reports.push((Kind::Feature, id, count)),
            0xa0 => {
                w.opened += 1;
                depth += 1;
                w.max_depth = w.max_depth.max(depth);
            }
            0xc0 => {
                w.closed += 1;
                depth -= 1;
            }
            _ => {}
        }
        i += 1 + size;
    }
    assert_eq!(i, descriptor.len(), "an item runs past the end");
    w
}

fn descriptor(unit: Unit) -> Vec<u8> {
    let mut out = [0u8; HID_REPORT_DESCRIPTOR_MAX];
    let n = hid_report_descriptor(unit, &mut out);
    out[..n].to_vec()
}

/// What a unit declares: output, input, then these feature ids.
fn expected(features: &[u8]) -> Vec<(Kind, u8, u32)> {
    let mut v = vec![(Kind::Output, 0x02, 63), (Kind::Input, 0x01, 63)];
    v.extend(features.iter().map(|&id| (Kind::Feature, id, 31)));
    v
}

const BASE_FEATURES: [u8; 10] = [0x03, 0x2d, 0x2e, 0x2f, 0x30, 0x31, 0x32, 0x34, 0x35, 0x36];
const FADER_FEATURES: [u8; 10] = [0x03, 0x2d, 0x2e, 0x2f, 0x30, 0x31, 0x32, 0x33, 0x34, 0x36];
const KNOB_FEATURES: [u8; 9] = [0x03, 0x2d, 0x2e, 0x2f, 0x30, 0x31, 0x32, 0x34, 0x36];

#[test]
fn every_unit_has_the_vendors_ids_and_strings() {
    assert_eq!(VENDOR_ID, 0x2516);
    assert_eq!(MANUFACTURER, "COOLER MASTER");
    assert_eq!(product_id(Unit::Base), 0x01f6);
    assert_eq!(product_id(Unit::Fader), 0x0200);
    assert_eq!(product_id(Unit::Knob), 0x0202);
    assert_eq!(product(Unit::Base), "Base, 4x6");
    assert_eq!(product(Unit::Fader), "5xFader, 4x2");
    assert_eq!(product(Unit::Knob), "3xKnob, 2x2");
}

#[test]
fn the_units_have_different_ids_and_strings() {
    for a in UNITS {
        for b in UNITS {
            if a != b {
                assert_ne!(product_id(a), product_id(b));
                assert_ne!(product(a), product(b));
            }
        }
    }
}

#[test]
fn the_endpoints_are_one_interrupt_pair_of_64_bytes() {
    assert_eq!(EP_IN, 0x81);
    assert_eq!(EP_OUT, 0x02);
    assert_eq!(EP_SIZE, 64);
    assert_eq!(usize::from(EP_SIZE), mh_protocol::REPORT_LEN);
    assert_eq!(EP_INTERVAL_MS, 3);
    assert_eq!(MAX_POWER_MA, 100);
}

#[test]
fn the_device_configuration_and_hid_descriptor_fields_are_the_vendors() {
    assert_eq!(USB_VERSION_BCD, 0x0110);
    assert_eq!(DEVICE_VERSION_BCD, 0x0000);
    assert_eq!(EP0_SIZE, 8);
    assert_eq!(CONFIG_ATTRIBUTES, 0x80);
    assert_eq!(HID_VERSION_BCD, 0x0110);
    assert_eq!(HID_COUNTRY, 0);
    assert_eq!(STRING_MANUFACTURER, 1);
    assert_eq!(STRING_PRODUCT, 2);
    assert_eq!(STRING_SERIAL, 3);
}

#[test]
fn the_declared_counts_are_the_report_lengths_without_the_id() {
    for unit in UNITS {
        for (kind, id, count) in walk(&descriptor(unit)).reports {
            let len = match kind {
                Kind::Feature => mh_protocol::FEATURE_LEN,
                Kind::Input | Kind::Output => mh_protocol::REPORT_LEN,
            };
            assert_eq!(count as usize, len - 1, "{unit:?} {kind:?} {id:02x}");
        }
    }
}

#[test]
fn the_base_declares_its_reports() {
    let d = descriptor(Unit::Base);
    assert_eq!(d.len(), 211);
    assert_eq!(walk(&d).reports, expected(&BASE_FEATURES));
}

#[test]
fn the_fader_lists_33_and_the_base_does_not() {
    let has = |unit, id| {
        walk(&descriptor(unit))
            .reports
            .contains(&(Kind::Feature, id, 31))
    };
    assert!(has(Unit::Fader, 0x33));
    assert!(!has(Unit::Base, 0x33));
    assert!(!has(Unit::Knob, 0x33));
    // 35 is the Base's alone: the tilt state.
    assert!(has(Unit::Base, 0x35));
    assert!(!has(Unit::Fader, 0x35));
    assert!(!has(Unit::Knob, 0x35));

    let fader = descriptor(Unit::Fader);
    assert_eq!(fader.len(), 211);
    assert_eq!(walk(&fader).reports, expected(&FADER_FEATURES));
}

#[test]
fn the_knob_declares_nine_features_and_is_shorter() {
    let knob = descriptor(Unit::Knob);
    assert_eq!(knob.len(), 194);
    assert_eq!(walk(&knob).reports, expected(&KNOB_FEATURES));
}

#[test]
fn every_descriptor_opens_one_collection_and_closes_it() {
    for unit in UNITS {
        let d = descriptor(unit);
        // Usage page 0c, usage 01, collection (application).
        assert_eq!(d[..6], [0x05, 0x0c, 0x09, 0x01, 0xa1, 0x01], "{unit:?}");
        assert_eq!(d[d.len() - 1], 0xc0, "{unit:?}");
        let w = walk(&d);
        assert_eq!((w.opened, w.closed, w.max_depth), (1, 1, 1), "{unit:?}");
    }
}

#[test]
fn every_entry_is_a_vendor_byte_value_with_the_same_shape() {
    for unit in UNITS {
        let d = descriptor(unit);
        let body = &d[6..d.len() - 1];
        assert_eq!(body.len() % 17, 0, "{unit:?}");
        for entry in body.chunks(17) {
            // Vendor usage page ff00 (as a usage), logical 0 to 255, 8 bits.
            assert_eq!(
                entry[..10],
                [0x0a, 0x00, 0xff, 0x15, 0x00, 0x26, 0xff, 0x00, 0x75, 0x08],
                "{unit:?}"
            );
        }
    }
}

#[test]
fn the_descriptors_fit_the_buffer() {
    for unit in UNITS {
        assert!(descriptor(unit).len() <= HID_REPORT_DESCRIPTOR_MAX);
    }
    let longest = UNITS.iter().map(|&u| descriptor(u).len()).max();
    assert_eq!(longest, Some(211));
}

#[test]
fn the_rest_of_the_buffer_is_left_alone() {
    for unit in UNITS {
        let mut out = [0xaa; HID_REPORT_DESCRIPTOR_MAX];
        let n = hid_report_descriptor(unit, &mut out);
        assert!(n < HID_REPORT_DESCRIPTOR_MAX);
        assert!(out[n..].iter().all(|&b| b == 0xaa), "{unit:?}");
        assert_eq!(out[n - 1], 0xc0, "{unit:?}");
    }
}

#[test]
fn every_entry_ends_with_a_two_byte_count_a_one_byte_id_and_the_main_item() {
    for unit in UNITS {
        let d = descriptor(unit);
        let reports = walk(&d).reports;
        let body = &d[6..d.len() - 1];
        assert_eq!(body.chunks(17).count(), reports.len(), "{unit:?}");
        for (entry, &(kind, id, count)) in body.chunks(17).zip(&reports) {
            let (item, data) = match kind {
                Kind::Output => (0x91, 0x02),
                Kind::Input => (0x81, 0x02),
                Kind::Feature => (0xb1, 0x04),
            };
            // Report count (two-byte item), report id (one-byte item), then
            // the main item with its one data byte.
            let [lo, hi] = (count as u16).to_le_bytes();
            assert_eq!(
                entry[10..],
                [0x96, lo, hi, 0x85, id, item, data],
                "{unit:?} {kind:?} {id:02x}"
            );
        }
    }
}
