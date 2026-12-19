//! GET replies for feature reports `2d` to `36`: every id on every unit, with
//! made-up values, pinned to the exact 32 bytes.

use mh_protocol::*;

const UNITS: [Unit; 3] = [Unit::Base, Unit::Fader, Unit::Knob];

/// The bytes, zero padded to a full reply.
fn pad(bytes: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    out[..bytes.len()].copy_from_slice(bytes);
    out
}

fn config() -> [u8; 16] {
    let mut c = [0u8; 16];
    for (i, b) in c.iter_mut().enumerate() {
        *b = 0xa0 + i as u8;
    }
    c
}

/// Inputs with values that differ everywhere.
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

fn reply(unit: Unit, id: u8) -> [u8; 32] {
    let config = config();
    let brightness = [10, 20, 30, 40, 50];
    let effects = [
        Effect::Static,
        Effect::Breathing,
        Effect::Wave,
        Effect::Water,
        Effect::Off,
    ];
    let positions = [11, 22, 33, 44, 55];
    get_reply(unit, id, &state(&config, &brightness, &effects, &positions))
}

#[test]
fn loader_2d_on_every_unit() {
    for unit in UNITS {
        assert_eq!(
            reply(unit, 0x2d),
            pad(&[
                0x2d, 0x0f, 0x11, 0x22, 0x33, 0x44, b'0', b'1', b'.', b'0', b'2', b'.', b'0', b'3',
                b'.', b'0', b'4'
            ]),
            "{unit:?}"
        );
    }
}

#[test]
fn application_2e_on_every_unit() {
    for unit in UNITS {
        assert_eq!(
            reply(unit, 0x2e),
            pad(&[
                0x2e, 0x0f, 0xde, 0xad, 0xbe, 0xef, b'9', b'0', b'.', b'0', b'0', b'.', b'0', b'1',
                b'.', b'0', b'0'
            ]),
            "{unit:?}"
        );
    }
}

#[test]
fn backup_2f_on_every_unit() {
    for unit in UNITS {
        assert_eq!(
            reply(unit, 0x2f),
            pad(&[
                0x2f, 0x0f, 0x55, 0x66, 0x77, 0x88, b'0', b'5', b'.', b'0', b'6', b'.', b'0', b'7',
                b'.', b'0', b'8'
            ]),
            "{unit:?}"
        );
    }
}

#[test]
fn serial_30_on_every_unit() {
    let mut want = vec![0x30, 19];
    want.extend_from_slice(b"MHEXAMPLE0000000001");
    for unit in UNITS {
        assert_eq!(reply(unit, 0x30), pad(&want), "{unit:?}");
    }
}

#[test]
fn device_info_31_on_every_unit() {
    for unit in UNITS {
        assert_eq!(reply(unit, 0x31), pad(&[0x31, 0x07]), "{unit:?}");
    }
}

#[test]
fn device_info_defaults_to_what_all_three_recorded_units_report() {
    for unit in UNITS {
        let state = State::default();
        assert_eq!(
            get_reply(unit, 0x31, &state),
            pad(&[0x31, DEVICE_INFO_DEFAULT])
        );
    }
    assert_eq!(DEVICE_INFO_DEFAULT, 20);
}

#[test]
fn brightness_32_per_unit() {
    assert_eq!(reply(Unit::Base, 0x32), pad(&[0x32, 1, 10]));
    assert_eq!(
        reply(Unit::Fader, 0x32),
        pad(&[0x32, 5, 10, 20, 30, 40, 50])
    );
    assert_eq!(reply(Unit::Knob, 0x32), pad(&[0x32, 3, 10, 20, 30]));
}

#[test]
fn fader_positions_33_only_on_the_fader() {
    assert_eq!(
        reply(Unit::Fader, 0x33),
        pad(&[0x33, 5, 11, 22, 33, 44, 55])
    );
    assert_eq!(reply(Unit::Base, 0x33), pad(&[0x33]));
    assert_eq!(reply(Unit::Knob, 0x33), pad(&[0x33]));
}

#[test]
fn effects_34_per_unit() {
    assert_eq!(reply(Unit::Base, 0x34), pad(&[0x34, 1, 1]));
    assert_eq!(reply(Unit::Fader, 0x34), pad(&[0x34, 5, 1, 2, 7, 8, 0]));
    assert_eq!(reply(Unit::Knob, 0x34), pad(&[0x34, 3, 1, 2, 7]));
}

#[test]
fn orientation_35_only_on_the_base() {
    assert_eq!(reply(Unit::Base, 0x35), pad(&[0x35, 0x00, 0x01]));
    assert_eq!(reply(Unit::Fader, 0x35), pad(&[0x35]));
    assert_eq!(reply(Unit::Knob, 0x35), pad(&[0x35]));
}

#[test]
fn orientation_35_follows_the_state_byte() {
    let config = config();
    for state_byte in [0, 1, 2, 0xff] {
        let mut s = state(&config, &[], &[], &[]);
        s.orientation = state_byte;
        assert_eq!(
            get_reply(Unit::Base, 0x35, &s),
            pad(&[0x35, 0x00, state_byte])
        );
        // The tilt input report carries the same byte.
        assert_eq!(tilt_report(state_byte)[4], state_byte);
    }
}

#[test]
fn config_info_36_on_every_unit() {
    let mut want = vec![0x36, 0x10];
    want.extend_from_slice(&config());
    for unit in UNITS {
        assert_eq!(reply(unit, 0x36), pad(&want), "{unit:?}");
    }
}

#[test]
fn short_config_is_zero_padded_and_keeps_the_length_byte() {
    let s = State {
        config: &[1, 2, 3],
        ..State::default()
    };
    for unit in UNITS {
        assert_eq!(get_reply(unit, 0x36, &s), pad(&[0x36, 0x10, 1, 2, 3]));
    }
}

#[test]
fn ids_outside_the_range_get_the_id_and_zeros() {
    for unit in UNITS {
        for id in (0..=0xffu8).filter(|id| !(0x2d..=0x36).contains(id)) {
            assert_eq!(reply(unit, id), pad(&[id]), "{unit:?} {id:#04x}");
        }
    }
}

#[test]
fn every_reply_starts_with_its_id() {
    for unit in UNITS {
        for id in 0..=0xffu8 {
            assert_eq!(reply(unit, id)[0], id);
        }
    }
}

#[test]
fn the_2e_version_starts_with_9() {
    for unit in UNITS {
        let r = reply(unit, 0x2e);
        assert_eq!(r[6], b'9');
        assert_eq!(&r[6..17], VERSION);
    }
}

#[test]
fn over_long_serial_is_cut_to_29_bytes() {
    let long = [b'S'; 100];
    let s = State {
        serial: &long,
        ..State::default()
    };
    for unit in UNITS {
        let r = get_reply(unit, 0x30, &s);
        assert_eq!(r[1], 29);
        assert_eq!(&r[2..31], &[b'S'; 29]);
        assert_eq!(r[31], 0);
    }
}

#[test]
fn over_long_version_is_cut_to_11_bytes() {
    let long = [b'V'; 100];
    let image = Image {
        crc: [1, 2, 3, 4],
        version: &long,
    };
    let s = State {
        loader: image,
        backup: image,
        ..State::default()
    };
    for unit in UNITS {
        for id in [0x2d, 0x2f] {
            let r = get_reply(unit, id, &s);
            assert_eq!(&r[..6], &[id, 0x0f, 1, 2, 3, 4]);
            assert_eq!(&r[6..17], &[b'V'; 11]);
            assert_eq!(&r[17..], &[0u8; 15]);
        }
    }
}

#[test]
fn short_version_is_zero_padded() {
    let s = State {
        loader: Image {
            crc: [0; 4],
            version: b"1.0",
        },
        ..State::default()
    };
    let r = get_reply(Unit::Base, 0x2d, &s);
    assert_eq!(&r[6..17], b"1.0\0\0\0\0\0\0\0\0");
}

#[test]
fn over_long_config_is_cut_to_16_bytes() {
    let long = [0x5a; 100];
    let s = State {
        config: &long,
        ..State::default()
    };
    for unit in UNITS {
        let r = get_reply(unit, 0x36, &s);
        assert_eq!(&r[..2], &[0x36, 0x10]);
        assert_eq!(&r[2..18], &[0x5a; 16]);
        assert_eq!(&r[18..], &[0u8; 14]);
    }
}

#[test]
fn over_long_brightness_is_cut_to_the_lights_and_levels_to_100() {
    let long = [250u8; 100];
    let s = State {
        brightness: &long,
        ..State::default()
    };
    for unit in UNITS {
        let r = get_reply(unit, 0x32, &s);
        let n = unit.lights();
        assert_eq!(usize::from(r[1]), n);
        assert_eq!(&r[2..2 + n], &vec![100u8; n][..]);
        assert!(r[2 + n..].iter().all(|&b| b == 0));
    }
}

#[test]
fn missing_inputs_read_as_zero() {
    let s = State::default();
    assert_eq!(get_reply(Unit::Fader, 0x32, &s), pad(&[0x32, 5]));
    assert_eq!(get_reply(Unit::Fader, 0x34, &s), pad(&[0x34, 5]));
    assert_eq!(get_reply(Unit::Fader, 0x33, &s), pad(&[0x33, 5]));
    assert_eq!(get_reply(Unit::Base, 0x30, &s), pad(&[0x30, 0]));
}

#[test]
fn over_long_effects_and_positions_are_cut() {
    let effects = [Effect::Rainbow; 40];
    let positions = [77u8; 40];
    let s = State {
        effects: &effects,
        fader_positions: &positions,
        ..State::default()
    };
    assert_eq!(
        get_reply(Unit::Fader, 0x34, &s),
        pad(&[0x34, 5, 9, 9, 9, 9, 9])
    );
    assert_eq!(
        get_reply(Unit::Fader, 0x33, &s),
        pad(&[0x33, 5, 77, 77, 77, 77, 77])
    );
}

#[test]
fn no_input_makes_get_reply_panic() {
    let big = [0xffu8; 300];
    let effects = [Effect::Rainbow; 300];
    for unit in UNITS {
        for len in [0, 1, 2, 5, 16, 17, 29, 30, 300] {
            let image = Image {
                crc: [0xff; 4],
                version: &big[..len],
            };
            let s = State {
                loader: image,
                backup: image,
                crc: [0xff; 4],
                serial: &big[..len],
                device_info: 0xff,
                brightness: &big[..len],
                effects: &effects[..len],
                fader_positions: &big[..len],
                orientation: 0xff,
                config: &big[..len],
            };
            for id in 0..=0xffu8 {
                assert_eq!(get_reply(unit, id, &s)[0], id);
            }
        }
    }
}
