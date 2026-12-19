use mh_protocol::*;

fn report(bytes: &[u8]) -> [u8; 64] {
    let mut r = [0u8; 64];
    r[..bytes.len()].copy_from_slice(bytes);
    r
}

#[test]
fn effect_on_the_base() {
    assert_eq!(
        parse(Unit::Base, &report(&[0x02, 0x2c, 0x00, 0x00, 0x03, 0x00])),
        Ok(Command::Effect {
            lights: Lights::One(0),
            effect: Effect::Strobe
        })
    );
}
#[test]
fn save_byte_is_accepted_and_ignored() {
    assert_eq!(
        parse(
            Unit::Base,
            &report(&[0x02, 0x2d, 0x00, 0xff, 1, 2, 3, 0x01])
        ),
        Ok(Command::Colour {
            lights: Lights::All,
            rgb: [1, 2, 3]
        })
    );
}
#[test]
fn brightness_clamps_and_keeps_zero() {
    assert_eq!(
        parse(Unit::Knob, &report(&[0x02, 0x2e, 0x02, 0x02, 250])),
        Ok(Command::Brightness {
            lights: Lights::One(2),
            level: 100
        })
    );
    assert_eq!(
        parse(Unit::Base, &report(&[0x02, 0x2e, 0x00, 0x00, 0])),
        Ok(Command::Brightness {
            lights: Lights::One(0),
            level: 0
        })
    );
}
#[test]
fn another_units_target_is_ignored() {
    assert_eq!(
        parse(Unit::Base, &report(&[0x02, 0x2c, 0x01, 0x00, 0x01])),
        Err(Ignored::OtherTarget)
    );
}
#[test]
fn bad_light_and_bad_effect_are_ignored() {
    assert_eq!(
        parse(Unit::Fader, &report(&[0x02, 0x2c, 0x01, 0x05, 0x01])),
        Err(Ignored::BadIndex)
    );
    assert_eq!(
        parse(Unit::Base, &report(&[0x02, 0x2c, 0x00, 0x00, 0x0a])),
        Err(Ignored::BadEffect)
    );
}
#[test]
fn vendor_service_commands_are_refused() {
    for cmd in [0x2a, 0x2b, 0x2f, 0x31, 0x32, 0x33, 0x49, 0x4a] {
        assert_eq!(
            parse(Unit::Base, &report(&[0x02, cmd, 0xff, 0xff, 0xff])),
            Ok(Command::Refused(cmd))
        );
    }
}
#[test]
fn calibration_byte_is_effect_speed_off_the_base() {
    assert_eq!(
        parse(Unit::Fader, &report(&[0x02, 0x2f, 70])),
        Ok(Command::EffectSpeed { speed: 70 })
    );
    assert_eq!(
        parse(Unit::Base, &report(&[0x02, 0x30, 200])),
        Ok(Command::EffectSpeed { speed: 100 })
    );
}
#[test]
fn per_led_write() {
    let r = report(&[0x02, 0x80, 20, 2, 9, 8, 7, 6, 5, 4]);
    assert_eq!(
        parse(Unit::Base, &r),
        Ok(Command::Leds {
            first: 20,
            rgb: &[9, 8, 7, 6, 5, 4],
            hold: false
        })
    );
}
#[test]
fn per_led_write_past_the_end_is_ignored() {
    assert_eq!(
        parse(Unit::Base, &report(&[0x02, 0x80, 21, 2, 1, 1, 1, 1, 1, 1])),
        Err(Ignored::BadLedRange)
    );
    assert_eq!(
        parse(Unit::Knob, &report(&[0x02, 0x80, 0, 10])),
        Err(Ignored::BadLedRange)
    );
    assert_eq!(
        parse(Unit::Base, &report(&[0x02, 0x80, 0, 0])),
        Err(Ignored::BadLedRange)
    );
    assert_eq!(
        parse(Unit::Fader, &report(&[0x02, 0x80, 0, 21])),
        Err(Ignored::BadLedRange)
    );
}
#[test]
fn malformed_reports_never_panic() {
    assert_eq!(parse(Unit::Base, &[]), Err(Ignored::TooShort));
    assert_eq!(parse(Unit::Base, &[0x02]), Err(Ignored::TooShort));
    assert_eq!(
        parse(Unit::Base, &[0x02, 0x2d, 0x00, 0x00, 1]),
        Err(Ignored::TooShort)
    );
    assert_eq!(
        parse(Unit::Base, &[0x02, 0x80, 0, 3, 1, 2, 3]),
        Err(Ignored::TooShort)
    );
    assert_eq!(
        parse(Unit::Base, &report(&[0x01, 0x2c])),
        Err(Ignored::NotOutput)
    );
    assert_eq!(
        parse(Unit::Base, &report(&[0x02, 0x99])),
        Err(Ignored::Unknown(0x99))
    );
    // Every unit, every command byte, every length up to a whole report, and
    // these fills after the report id and command: all 0x00, all 0xff, the
    // unit's own target byte at index 2 (the Lighting commands then reach
    // their Light index), and an LED count of 1 to 20 at index 3 (the `80`
    // command then reaches its success path).
    let mut fills: Vec<(String, [u8; 64])> = vec![
        ("all 00".to_string(), [0x00; 64]),
        ("all ff".to_string(), [0xff; 64]),
    ];
    for unit in [Unit::Base, Unit::Fader, Unit::Knob] {
        let mut r = [0x01; 64];
        r[2] = unit.target().expect("these three have a target");
        fills.push((format!("target of {unit:?}"), r));
    }
    for count in 1..=20u8 {
        let mut r = [0x00; 64];
        r[3] = count;
        fills.push((format!("count {count}"), r));
    }
    for unit in [Unit::Base, Unit::Fader, Unit::Knob] {
        for cmd in 0..=255u8 {
            for (fill, bytes) in &fills {
                let mut r = *bytes;
                r[0] = 0x02;
                r[1] = cmd;
                for len in 0..=64 {
                    let report = &r[..len];
                    let got = std::panic::catch_unwind(|| parse(unit, report))
                        .unwrap_or_else(|_| {
                            panic!("parse panicked: {unit:?}, command {cmd:#04x}, {fill}, length {len}")
                        });
                    if let Ok(Command::Leds { rgb, .. }) = got {
                        assert_eq!(cmd, 0x80, "{unit:?}, {fill}, length {len}");
                        assert_eq!(
                            rgb.len(),
                            3 * usize::from(r[3]),
                            "{unit:?}, {fill}, length {len}"
                        );
                    }
                }
            }
        }
    }
}
#[test]
fn tilt() {
    assert_eq!(&tilt_report(1)[..6], &[0x01, 0x2b, 0x01, 0x00, 0x01, 0x00]);
}
