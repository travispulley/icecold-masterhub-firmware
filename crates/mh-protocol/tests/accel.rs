use mh_protocol::{
    accel_report, parse, AccelRequest, Command, Ignored, Unit, ACCEL_SAMPLES_PER_REPORT, REPORT_LEN,
};

#[test]
fn the_three_modes_parse_on_the_base() {
    assert_eq!(
        parse(Unit::Base, &[2, 0x81, 0]),
        Ok(Command::Accel(AccelRequest::Stop))
    );
    assert_eq!(
        parse(Unit::Base, &[2, 0x81, 1, 0x90, 0x01]),
        Ok(Command::Accel(AccelRequest::Stream { rate: 400 }))
    );
    assert_eq!(
        parse(Unit::Base, &[2, 0x81, 2]),
        Ok(Command::Accel(AccelRequest::Once))
    );
    assert_eq!(
        parse(Unit::Base, &[2, 0x81, 1, 0, 0]),
        Ok(Command::Accel(AccelRequest::Stream { rate: 0 }))
    );
}

#[test]
fn a_full_64_byte_report_parses_and_trailing_bytes_are_not_looked_at() {
    let mut r = [0xffu8; REPORT_LEN];
    r[..5].copy_from_slice(&[2, 0x81, 1, 0xe8, 0x03]);
    assert_eq!(
        parse(Unit::Base, &r),
        Ok(Command::Accel(AccelRequest::Stream { rate: 1000 }))
    );
}

#[test]
fn bad_81_reports_are_dropped_with_the_right_reason() {
    assert_eq!(parse(Unit::Base, &[2, 0x81]), Err(Ignored::TooShort));
    assert_eq!(parse(Unit::Base, &[2, 0x81, 3]), Err(Ignored::BadMode));
    assert_eq!(
        parse(Unit::Base, &[2, 0x81, 0xff, 0, 0]),
        Err(Ignored::BadMode)
    );
    assert_eq!(parse(Unit::Base, &[2, 0x81, 1]), Err(Ignored::TooShort));
    assert_eq!(
        parse(Unit::Base, &[2, 0x81, 1, 0x90]),
        Err(Ignored::TooShort)
    );
}

#[test]
fn the_fader_and_knob_do_not_know_the_command() {
    for unit in [Unit::Fader, Unit::Knob] {
        assert_eq!(
            parse(unit, &[2, 0x81, 1, 0x90, 0x01]),
            Err(Ignored::Unknown(0x81))
        );
        assert_eq!(parse(unit, &[2, 0x81]), Err(Ignored::Unknown(0x81)));
    }
}

#[test]
fn one_sample_report_has_every_byte_in_its_place() {
    let r = accel_report(0x1234, 400, &[[1, -2, 1024]]);
    let mut want = [0u8; REPORT_LEN];
    want[..15].copy_from_slice(&[
        1, 0x81, 11, 0, 0x34, 0x12, 0x90, 0x01, 1, 1, 0, 0xfe, 0xff, 0x00, 0x04,
    ]);
    assert_eq!(r, want);
}

#[test]
fn nine_samples_fill_the_report_to_byte_62_and_a_tenth_is_left_out() {
    let ten: [[i16; 3]; 10] =
        core::array::from_fn(|i| [i as i16, -(i as i16), i16::MIN + i as i16]);
    let r = accel_report(65535, 65535, &ten);
    assert_eq!(
        &r[..9],
        &[
            1,
            0x81,
            59,
            0,
            0xff,
            0xff,
            0xff,
            0xff,
            ACCEL_SAMPLES_PER_REPORT as u8
        ]
    );
    for (i, s) in ten.iter().take(9).enumerate() {
        for (axis, v) in s.iter().enumerate() {
            let at = 9 + 6 * i + 2 * axis;
            assert_eq!(
                i16::from_le_bytes([r[at], r[at + 1]]),
                *v,
                "sample {i} axis {axis}"
            );
        }
    }
    assert_eq!(r[63], 0);
    assert_eq!(accel_report(65535, 65535, &ten[..9]), r);
}

#[test]
fn no_samples_gives_a_count_of_zero() {
    let r = accel_report(7, 0, &[]);
    let mut want = [0u8; REPORT_LEN];
    want[..9].copy_from_slice(&[1, 0x81, 5, 0, 7, 0, 0, 0, 0]);
    assert_eq!(r, want);
}

#[test]
fn no_81_report_of_any_length_or_mode_panics() {
    for unit in [Unit::Base, Unit::Fader, Unit::Knob] {
        for mode in 0..=255u8 {
            for len in 0..=REPORT_LEN {
                let mut r = [0xa5u8; REPORT_LEN];
                r[0] = 2;
                r[1] = 0x81;
                r[2] = mode;
                let result = parse(unit, &r[..len]);
                if unit != Unit::Base && len >= 2 {
                    assert_eq!(result, Err(Ignored::Unknown(0x81)), "{unit:?} {mode} {len}");
                }
            }
        }
    }
}
