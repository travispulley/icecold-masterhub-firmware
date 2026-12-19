//! The reports of every LED its own (docs/per-led.md): `82` to `85`, and
//! the hold bit of `80`.

use mh_protocol::{
    bus_time_report, parse, BusTimeReply, BusTimeRequest, Command, Commit, Ignored, Keyframe,
    LedSource, Unit, MAX_KEYFRAMES, MAX_LEDS_PER_SOURCE, PER_LED_VERSION, TIMELINE_SLOTS,
};

const LIT: [Unit; 3] = [Unit::Base, Unit::Fader, Unit::Knob];

fn report(bytes: &[u8]) -> [u8; 64] {
    let mut r = [0u8; 64];
    r[..bytes.len()].copy_from_slice(bytes);
    r
}

fn key(at: u16, rgb: [u8; 3], fade: bool) -> Keyframe {
    Keyframe { at, rgb, fade }
}

/// An `83` report: the slot, the period and the keyframes as (at, flags).
fn timeline(slot: u8, period: u16, keys: &[(u16, u8)]) -> [u8; 64] {
    let mut r = report(&[0x02, 0x83, slot]);
    r[3..5].copy_from_slice(&period.to_le_bytes());
    r[5] = keys.len() as u8;
    for (i, (at, flags)) in keys.iter().enumerate() {
        let o = 6 + 6 * i;
        r[o..o + 2].copy_from_slice(&at.to_le_bytes());
        r[o + 2..o + 5].copy_from_slice(&[i as u8, 100, 200]);
        r[o + 5] = *flags;
    }
    r
}

#[test]
fn the_numbers_of_the_contract() {
    assert_eq!(TIMELINE_SLOTS, 16);
    assert_eq!(MAX_KEYFRAMES, 8);
    assert_eq!(MAX_LEDS_PER_SOURCE, 27);
    assert_eq!(PER_LED_VERSION, 1);
}

#[test]
fn bus_time_is_asked_or_set() {
    for unit in LIT {
        assert_eq!(
            parse(unit, &report(&[0x02, 0x82, 0x00])),
            Ok(Command::BusTime(BusTimeRequest::Ask))
        );
        assert_eq!(
            parse(unit, &report(&[0x02, 0x82, 0x01, 0x78, 0x56, 0x34, 0x12])),
            Ok(Command::BusTime(BusTimeRequest::Set(0x1234_5678)))
        );
        assert_eq!(
            parse(unit, &report(&[0x02, 0x82, 0x02])),
            Err(Ignored::BadMode)
        );
    }
    assert_eq!(parse(Unit::Base, &[0x02, 0x82]), Err(Ignored::TooShort));
    assert_eq!(
        parse(Unit::Base, &[0x02, 0x82, 0x00]),
        Ok(Command::BusTime(BusTimeRequest::Ask))
    );
    assert_eq!(
        parse(Unit::Base, &[0x02, 0x82, 0x01, 1, 2, 3]),
        Err(Ignored::TooShort)
    );
}

#[test]
fn the_bus_time_reply() {
    let r = bus_time_report(BusTimeReply {
        set: true,
        waiting: false,
        time: 0x1234_5678,
        commits: 0xfe,
    });
    let mut want = [0u8; 64];
    want[..13].copy_from_slice(&[
        0x01, 0x82, 0x09, 0x00, 0x01, 0x78, 0x56, 0x34, 0x12, 0xfe, 0x01, 16, 8,
    ]);
    assert_eq!(r, want);
    let flags = |set, waiting| {
        bus_time_report(BusTimeReply {
            set,
            waiting,
            time: 0,
            commits: 0,
        })[4]
    };
    assert_eq!(
        [flags(false, false), flags(false, true), flags(true, true)],
        [0, 2, 3]
    );
}

#[test]
fn a_timeline_is_defined() {
    let r = timeline(15, 1000, &[(0, 0), (500, 1)]);
    let Ok(Command::Timeline {
        slot,
        period,
        keyframes,
    }) = parse(Unit::Knob, &r)
    else {
        panic!("{:?}", parse(Unit::Knob, &r));
    };
    assert_eq!((slot, period, keyframes.len()), (15, 1000, 2));
    assert!(!keyframes.is_empty());
    let keys: Vec<Keyframe> = keyframes.iter().collect();
    assert_eq!(
        keys,
        [key(0, [0, 100, 200], false), key(500, [1, 100, 200], true)]
    );
}

#[test]
fn eight_keyframes_end_at_byte_53() {
    let keys: Vec<(u16, u8)> = (0..8).map(|i| (i * 100, 1)).collect();
    let r = timeline(0, 65535, &keys);
    assert!(r[54..].iter().all(|&b| b == 0) && r[53] == 1);
    let Ok(Command::Timeline { keyframes, .. }) = parse(Unit::Base, &r[..54]) else {
        panic!();
    };
    assert_eq!(keyframes.len(), 8);
    assert_eq!(keyframes.iter().last().unwrap().at, 700);
    assert_eq!(parse(Unit::Base, &r[..53]), Err(Ignored::TooShort));
}

#[test]
fn a_period_of_0_empties_the_slot() {
    let r = timeline(3, 0, &[]);
    let Ok(Command::Timeline {
        slot,
        period,
        keyframes,
    }) = parse(Unit::Fader, &r)
    else {
        panic!();
    };
    assert_eq!((slot, period), (3, 0));
    assert!(keyframes.is_empty());
    assert_eq!(keyframes.iter().count(), 0);
    assert_eq!(
        parse(Unit::Fader, &timeline(3, 0, &[(0, 0)])),
        Err(Ignored::BadTimeline)
    );
}

#[test]
fn a_timeline_that_breaks_a_rule_is_dropped() {
    let bad = |r: [u8; 64]| parse(Unit::Base, &r).map(|_| ());
    assert_eq!(bad(timeline(16, 10, &[(0, 0)])), Err(Ignored::BadSlot));
    assert_eq!(bad(timeline(0, 10, &[])), Err(Ignored::BadTimeline));
    let nine: Vec<(u16, u8)> = (0..9).map(|i| (i, 0)).collect();
    assert_eq!(bad(timeline(0, 100, &nine)), Err(Ignored::BadTimeline));
    assert_eq!(bad(timeline(0, 10, &[(10, 0)])), Err(Ignored::BadTimeline));
    assert_eq!(
        bad(timeline(0, 10, &[(4, 0), (4, 0)])),
        Err(Ignored::BadTimeline)
    );
    assert_eq!(
        bad(timeline(0, 10, &[(4, 0), (3, 0)])),
        Err(Ignored::BadTimeline)
    );
    assert_eq!(bad(timeline(0, 10, &[(4, 2)])), Err(Ignored::BadTimeline));
    assert_eq!(
        bad(timeline(0, 10, &[(4, 0x81)])),
        Err(Ignored::BadTimeline)
    );
    assert!(bad(timeline(0, 1, &[(0, 1)])).is_ok());
    assert_eq!(
        parse(Unit::Base, &[0x02, 0x83, 0, 10, 0]),
        Err(Ignored::TooShort)
    );
    assert_eq!(
        parse(Unit::Base, &timeline(0, 10, &[(1, 0), (2, 0)])[..17]),
        Err(Ignored::TooShort)
    );
}

#[test]
fn leds_are_given_back_to_their_light() {
    assert_eq!(
        parse(Unit::Base, &report(&[0x02, 0x84, 2, 20, 0x00])),
        Ok(Command::Source {
            first: 2,
            count: 20,
            source: LedSource::Effect
        })
    );
    // Without phases the count is not held to 27: a Fader's 40 go in one.
    assert_eq!(
        parse(Unit::Fader, &[0x02, 0x84, 0, 40, 0x00]),
        Ok(Command::Source {
            first: 0,
            count: 40,
            source: LedSource::Effect
        })
    );
    assert_eq!(
        parse(Unit::Fader, &report(&[0x02, 0x84, 1, 40, 0x00])),
        Err(Ignored::BadLedRange)
    );
    assert_eq!(
        parse(Unit::Fader, &report(&[0x02, 0x84, 0, 0, 0x00])),
        Err(Ignored::BadLedRange)
    );
    assert_eq!(
        parse(Unit::Fader, &[0x02, 0x84, 0, 1]),
        Err(Ignored::TooShort)
    );
}

#[test]
fn leds_are_given_a_timeline() {
    let r = report(&[
        0x02, 0x84, 6, 3, 0x01, 15, 0x78, 0x56, 0x34, 0x12, 0x00, 0x00, 0xff, 0xff, 0x01, 0x02,
    ]);
    let Ok(Command::Source {
        first,
        count,
        source:
            LedSource::Timeline {
                slot,
                start,
                phases,
            },
    }) = parse(Unit::Knob, &r)
    else {
        panic!("{:?}", parse(Unit::Knob, &r));
    };
    assert_eq!((first, count, slot, start), (6, 3, 15, 0x1234_5678));
    assert_eq!(phases.len(), 3);
    assert!(!phases.is_empty());
    assert_eq!(phases.iter().collect::<Vec<u16>>(), [0, 65535, 0x0201]);
    assert_eq!(parse(Unit::Knob, &r[..15]), Err(Ignored::TooShort));
    assert!(parse(Unit::Knob, &r[..16]).is_ok());
}

#[test]
fn twenty_seven_leds_with_phases_end_at_byte_63() {
    let mut r = [0xffu8; 64];
    r[..10].copy_from_slice(&[0x02, 0x84, 13, 27, 0x01, 0, 0, 0, 0, 0]);
    let Ok(Command::Source {
        source: LedSource::Timeline { phases, .. },
        ..
    }) = parse(Unit::Fader, &r)
    else {
        panic!();
    };
    assert_eq!(phases.len(), 27);
    assert!(phases.iter().all(|p| p == 0xffff));
    r[3] = 28;
    r[2] = 0;
    assert_eq!(parse(Unit::Fader, &r), Err(Ignored::BadLedRange));
}

#[test]
fn a_source_that_breaks_a_rule_is_dropped() {
    let with = |first, count, source, slot| report(&[0x02, 0x84, first, count, source, slot]);
    assert_eq!(
        parse(Unit::Base, &with(0, 1, 0x02, 0)),
        Err(Ignored::BadSource)
    );
    assert_eq!(
        parse(Unit::Base, &with(0, 1, 0xff, 0)),
        Err(Ignored::BadSource)
    );
    assert_eq!(
        parse(Unit::Base, &with(0, 1, 0x01, 16)),
        Err(Ignored::BadSlot)
    );
    assert_eq!(
        parse(Unit::Base, &with(0, 0, 0x01, 0)),
        Err(Ignored::BadLedRange)
    );
    assert_eq!(
        parse(Unit::Base, &with(21, 2, 0x01, 0)),
        Err(Ignored::BadLedRange)
    );
    assert_eq!(
        parse(Unit::Knob, &with(0, 10, 0x01, 0)),
        Err(Ignored::BadLedRange)
    );
    assert!(parse(Unit::Base, &with(21, 1, 0x01, 15)).is_ok());
}

#[test]
fn a_commit_at_a_bus_time_now_or_forgotten() {
    for unit in LIT {
        assert_eq!(
            parse(unit, &report(&[0x02, 0x85, 0x00, 0x78, 0x56, 0x34, 0x12])),
            Ok(Command::Commit(Commit::At(0x1234_5678)))
        );
        assert_eq!(
            parse(unit, &[0x02, 0x85, 0x01]),
            Ok(Command::Commit(Commit::Now))
        );
        assert_eq!(
            parse(unit, &[0x02, 0x85, 0x02]),
            Ok(Command::Commit(Commit::Forget))
        );
        assert_eq!(parse(unit, &[0x02, 0x85, 0x03]), Err(Ignored::BadMode));
    }
    assert_eq!(parse(Unit::Base, &[0x02, 0x85]), Err(Ignored::TooShort));
    assert_eq!(
        parse(Unit::Base, &[0x02, 0x85, 0x00, 1, 2, 3]),
        Err(Ignored::TooShort)
    );
}

#[test]
fn bit_7_of_the_count_of_80_means_hold() {
    assert_eq!(
        parse(
            Unit::Base,
            &report(&[0x02, 0x80, 20, 0x82, 9, 8, 7, 6, 5, 4])
        ),
        Ok(Command::Leds {
            first: 20,
            rgb: &[9, 8, 7, 6, 5, 4],
            hold: true
        })
    );
    assert_eq!(
        parse(Unit::Base, &report(&[0x02, 0x80, 0, 0x80])),
        Err(Ignored::BadLedRange)
    );
    assert_eq!(
        parse(Unit::Base, &report(&[0x02, 0x80, 0, 0x95])),
        Err(Ignored::BadLedRange)
    );
    assert!(matches!(
        parse(Unit::Fader, &report(&[0x02, 0x80, 20, 0x94])),
        Ok(Command::Leds { hold: true, rgb, .. }) if rgb.len() == 60
    ));
}

#[test]
fn the_roller_knows_none_of_them() {
    for cmd in 0x80..=0x85u8 {
        assert_eq!(
            parse(Unit::Roller, &report(&[0x02, cmd, 0, 1])),
            Err(Ignored::Unknown(cmd))
        );
    }
}

#[test]
fn no_bytes_make_the_new_reports_panic_and_what_parses_keeps_the_rules() {
    // A small generator, so the sweep is the same on every run.
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for round in 0..60_000u32 {
        let mut r = [0u8; 64];
        for b in r.iter_mut() {
            *b = next() as u8;
        }
        r[0] = 0x02;
        r[1] = 0x80 + (round % 6) as u8;
        // Half the rounds, small values where the rules look, so that many
        // reports parse.
        if round % 2 == 0 {
            r[2] %= 24;
            r[3] %= 30;
            r[4] %= 3;
            r[5] %= 18;
        }
        let unit = LIT[(round / 6 % 3) as usize];
        let len = 64 - (next() % 8) as usize * (round % 5 == 0) as usize * 8;
        match parse(unit, &r[..len]) {
            Ok(Command::Timeline {
                slot,
                period,
                keyframes,
            }) => {
                assert!(slot < 16);
                assert_eq!(period == 0, keyframes.is_empty());
                assert!(keyframes.len() <= 8);
                let mut last = None;
                for k in keyframes.iter() {
                    assert!(k.at < period && last.is_none_or(|l| l < k.at));
                    last = Some(k.at);
                }
            }
            Ok(Command::Source {
                first,
                count,
                source,
            }) => {
                assert!(count >= 1 && first + count <= unit.leds());
                if let LedSource::Timeline { slot, phases, .. } = source {
                    assert!(slot < 16 && phases.len() == count && count <= 27);
                    assert_eq!(phases.iter().count(), count);
                }
            }
            Ok(Command::Leds { first, rgb, .. }) => {
                assert!(!rgb.is_empty() && first + rgb.len() / 3 <= unit.leds());
            }
            _ => {}
        }
    }
}
