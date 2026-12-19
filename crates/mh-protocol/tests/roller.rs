//! The Roller Module: no Lights and no LEDs, the commands it ignores, the GET
//! replies it shares with the Knob, its turn report and its USB identity.

use mh_protocol::usb::*;
use mh_protocol::*;

/// A zero-filled output report that starts with `head`.
fn out(head: &[u8]) -> [u8; 64] {
    let mut r = [0u8; 64];
    r[..head.len()].copy_from_slice(head);
    r
}

const SERVICE: [u8; 7] = [0x2a, 0x2b, 0x31, 0x32, 0x33, 0x49, 0x4a];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Input,
    Output,
    Feature,
}

/// Reads a report descriptor item by item and collects one
/// `(kind, report id, count)` for every Input, Output and Feature item, using
/// the report id and report count that were set before it.
fn walk(descriptor: &[u8]) -> Vec<(Kind, u8, u32)> {
    let mut reports = Vec::new();
    let (mut id, mut count) = (0u8, 0u32);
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
            0x80 => reports.push((Kind::Input, id, count)),
            0x90 => reports.push((Kind::Output, id, count)),
            0xb0 => reports.push((Kind::Feature, id, count)),
            _ => {}
        }
        i += 1 + size;
    }
    assert_eq!(i, descriptor.len(), "an item runs past the end");
    reports
}

fn descriptor(unit: Unit) -> Vec<u8> {
    let mut out = [0u8; HID_REPORT_DESCRIPTOR_MAX];
    let n = hid_report_descriptor(unit, &mut out);
    out[..n].to_vec()
}

#[test]
fn the_roller_has_no_lights_leds_or_target() {
    assert_eq!(Unit::Roller.lights(), 0);
    assert_eq!(Unit::Roller.leds(), 0);
    assert_eq!(Unit::Roller.target(), None);
    assert_eq!(Unit::Base.target(), Some(0));
    assert_eq!(Unit::Fader.target(), Some(1));
    assert_eq!(Unit::Knob.target(), Some(2));
}

#[test]
fn a_roller_does_not_know_the_lighting_commands() {
    for cmd in [0x2c, 0x2d, 0x2e, 0x2f, 0x30] {
        for third in [0x00, 0x01, 0x02, 0x03, 0xff] {
            assert_eq!(
                parse(Unit::Roller, &out(&[0x02, cmd, third, 0xff, 5, 6, 7])),
                Err(Ignored::Unknown(cmd)),
                "{cmd:02x} {third:02x}"
            );
        }
    }
}

#[test]
fn a_roller_does_not_know_80_or_81() {
    assert_eq!(
        parse(Unit::Roller, &out(&[0x02, 0x80, 0, 1, 9, 9, 9])),
        Err(Ignored::Unknown(0x80))
    );
    assert_eq!(
        parse(Unit::Roller, &out(&[0x02, 0x81, 1, 100, 0])),
        Err(Ignored::Unknown(0x81))
    );
    assert_eq!(
        parse(Unit::Roller, &[0x02, 0x81]),
        Err(Ignored::Unknown(0x81))
    );
}

#[test]
fn a_roller_refuses_the_service_commands() {
    for cmd in SERVICE {
        assert_eq!(
            parse(Unit::Roller, &out(&[0x02, cmd])),
            Ok(Command::Refused(cmd)),
            "{cmd:02x}"
        );
    }
}

#[test]
fn a_roller_ignores_short_and_foreign_reports() {
    assert_eq!(parse(Unit::Roller, &[]), Err(Ignored::TooShort));
    assert_eq!(parse(Unit::Roller, &[0x02]), Err(Ignored::TooShort));
    assert_eq!(
        parse(Unit::Roller, &out(&[0x01, 0x2a])),
        Err(Ignored::NotOutput)
    );
}

#[test]
fn no_report_makes_a_roller_parse_panic() {
    for cmd in 0..=255u8 {
        for len in [2usize, 3, 4, 5, 7, 64] {
            for fill in [0x00u8, 0x01, 0xff] {
                let mut report = vec![fill; len];
                report[0] = 0x02;
                report[1] = cmd;
                let got = parse(Unit::Roller, &report);
                if SERVICE.contains(&cmd) {
                    assert_eq!(got, Ok(Command::Refused(cmd)), "{cmd:02x} {len} {fill:02x}");
                } else {
                    assert_eq!(
                        got,
                        Err(Ignored::Unknown(cmd)),
                        "{cmd:02x} {len} {fill:02x}"
                    );
                }
            }
        }
    }
}

/// Made-up values that differ everywhere. The Lighting slices are not empty on
/// purpose.
fn state<'a>(
    config: &'a [u8],
    brightness: &'a [u8],
    effects: &'a [Effect],
    positions: &'a [u8],
) -> State<'a> {
    State {
        loader: Image {
            crc: [0x11, 0x22, 0x33, 0x44],
            version: b"01.02.03.04",
        },
        backup: Image {
            crc: [0x55, 0x66, 0x77, 0x88],
            version: b"05.06.07.08",
        },
        crc: [0xde, 0xad, 0xbe, 0xef],
        serial: b"MHEXAMPLE0000000001",
        device_info: 0x07,
        brightness,
        effects,
        fader_positions: positions,
        orientation: 1,
        config,
    }
}

fn config() -> [u8; 16] {
    let mut c = [0u8; 16];
    for (i, b) in c.iter_mut().enumerate() {
        *b = 0xa0 + i as u8;
    }
    c
}

#[test]
fn the_roller_answers_the_common_gets() {
    let config = config();
    let brightness = [10, 20, 30, 40, 50];
    let effects = [Effect::Static, Effect::Breathing, Effect::Wave];
    let positions = [11, 22, 33, 44, 55];
    let state = state(&config, &brightness, &effects, &positions);
    let get = |id| get_reply(Unit::Roller, id, &state);

    let r = get(0x2e);
    assert_eq!(r[..2], [0x2e, 0x0f]);
    assert_eq!(r[2..6], [0xde, 0xad, 0xbe, 0xef]);
    assert_eq!(&r[6..17], VERSION);

    let r = get(0x30);
    assert_eq!(r[0], 0x30);
    assert_eq!(usize::from(r[1]), state.serial.len());
    assert_eq!(&r[2..2 + state.serial.len()], state.serial);

    let r = get(0x31);
    assert_eq!(r[..2], [0x31, 0x07]);
    assert!(r[2..].iter().all(|&b| b == 0));

    let r = get(0x36);
    assert_eq!(r[..2], [0x36, 0x10]);
    assert_eq!(r[2..18], config);

    for id in [0x2d, 0x2e, 0x2f, 0x30, 0x31, 0x36] {
        assert_eq!(get(id), get_reply(Unit::Knob, id, &state), "{id:02x}");
    }
}

#[test]
fn the_roller_has_nothing_at_32_to_35() {
    let config = config();
    let brightness = [10, 20, 30, 40, 50];
    let effects = [Effect::Static, Effect::Breathing, Effect::Wave];
    let positions = [11, 22, 33, 44, 55];
    let state = state(&config, &brightness, &effects, &positions);
    for id in [0x32, 0x33, 0x34, 0x35] {
        let mut want = [0u8; 32];
        want[0] = id;
        assert_eq!(get_reply(Unit::Roller, id, &state), want, "{id:02x}");
    }
}

#[test]
fn the_turn_report_has_the_vendors_bytes() {
    let r = roller_report([Roll::Down, Roll::Still]);
    assert_eq!(r[..8], [0x01, 0x2a, 0x04, 0x00, 0x01, 0x02, 0x01, 0xff]);
    assert!(r[8..].iter().all(|&b| b == 0));
    assert_eq!(r.len(), 64);

    let r = roller_report([Roll::Still, Roll::Up]);
    assert_eq!(r[..8], [0x01, 0x2a, 0x04, 0x00, 0x01, 0x02, 0xff, 0x00]);
    assert!(r[8..].iter().all(|&b| b == 0));
    assert_eq!(r.len(), 64);

    let r = roller_report([Roll::Up, Roll::Down]);
    assert_eq!(r[6..8], [0x00, 0x01]);
    assert!(r[8..].iter().all(|&b| b == 0));
    assert_eq!(r.len(), 64);
    assert_eq!(ROLLERS, 2);
}

#[test]
fn the_roller_has_its_own_usb_identity() {
    assert_eq!(product_id(Unit::Roller), 0x0204);
    assert_eq!(product(Unit::Roller), "2xRoller, 4x1");
    for other in [Unit::Base, Unit::Fader, Unit::Knob] {
        assert_ne!(product_id(Unit::Roller), product_id(other));
        assert_ne!(product(Unit::Roller), product(other));
    }
}

#[test]
fn the_roller_declares_seven_features_in_160_bytes() {
    let mut buf = [0xaa; HID_REPORT_DESCRIPTOR_MAX];
    let n = hid_report_descriptor(Unit::Roller, &mut buf);
    assert_eq!(n, 160);
    assert_eq!(buf[..6], [0x05, 0x0c, 0x09, 0x01, 0xa1, 0x01]);
    assert_eq!(buf[n - 1], 0xc0);
    assert!(buf[n..].iter().all(|&b| b == 0xaa));

    let mut want = vec![(Kind::Output, 0x02, 63), (Kind::Input, 0x01, 63)];
    want.extend(
        [0x03, 0x2d, 0x2e, 0x2f, 0x30, 0x31, 0x36]
            .iter()
            .map(|&id| (Kind::Feature, id, 31)),
    );
    assert_eq!(walk(&buf[..n]), want);
}

#[test]
fn the_roller_descriptor_is_the_knobs_without_32_and_34() {
    let knob = descriptor(Unit::Knob);
    let (head, body) = knob.split_at(6);
    let (entries, tail) = body.split_at(body.len() - 1);
    let mut want = head.to_vec();
    for entry in entries.chunks(17) {
        // The report id is the second to last item's data: entry[14].
        if !matches!(entry[14], 0x32 | 0x34) {
            want.extend_from_slice(entry);
        }
    }
    want.extend_from_slice(tail);
    assert_eq!(knob.len() - want.len(), 34);
    assert_eq!(descriptor(Unit::Roller), want);
}
