//! The timeline evaluator against the contract (docs/per-led.md) and its
//! test vectors.

use mh_lighting::{Keyframe, Rgb, Timeline, MAX_KEYFRAMES};
use serde_json::Value;

fn rgb(v: &Value) -> Rgb {
    let c = |i: usize| u8::try_from(v[i].as_u64().unwrap()).unwrap();
    Rgb {
        r: c(0),
        g: c(1),
        b: c(2),
    }
}

fn key(at: u16, r: u8, g: u8, b: u8, fade: bool) -> Keyframe {
    Keyframe {
        at,
        colour: Rgb { r, g, b },
        fade,
    }
}

fn u32_of(v: &Value) -> u32 {
    u32::try_from(v.as_u64().unwrap()).unwrap()
}

#[test]
fn every_vector_of_the_contract() {
    let file: Value = serde_json::from_str(include_str!("vectors/timelines.json")).unwrap();
    let cases = file["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 71);
    for case in cases {
        let name = case["timeline"].as_str().unwrap();
        let t = &file["timelines"][name];
        let keys: Vec<Keyframe> = t["keyframes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| Keyframe {
                at: u16::try_from(k["at"].as_u64().unwrap()).unwrap(),
                colour: rgb(&k["colour"]),
                fade: k["fade"].as_bool().unwrap(),
            })
            .collect();
        let period = u16::try_from(t["period"].as_u64().unwrap()).unwrap();
        let timeline = Timeline::new(period, &keys).unwrap_or_else(|| panic!("{name} is valid"));
        let (bus, start) = (u32_of(&case["bus_time"]), u32_of(&case["start"]));
        let phase = u16::try_from(case["phase"].as_u64().unwrap()).unwrap();
        assert_eq!(
            timeline.position(bus, start, phase),
            u32_of(&case["position"]),
            "{case}"
        );
        assert_eq!(
            timeline.colour_at(bus, start, phase),
            rgb(&case["colour"]),
            "{case}"
        );
    }
}

#[test]
fn the_hand_checked_rows_of_the_contract() {
    let blink = Timeline::new(1000, &[key(0, 255, 0, 0, false), key(500, 0, 0, 0, false)]).unwrap();
    let red = Rgb { r: 255, g: 0, b: 0 };
    let dark = Rgb::default();
    assert_eq!(blink.colour_at(499, 0, 0), red);
    assert_eq!(blink.colour_at(500, 0, 0), dark);
    // A start just before the clock wrapped is 11 ms ago.
    assert_eq!(blink.position(5, 4294967290, 0), 11);
    // Half the clock's range away reads as in the past.
    assert_eq!(blink.position(0, 2147483648, 0), 352);
    assert_eq!(blink.position(10, 0, 65535), 545);
    let breathe =
        Timeline::new(3000, &[key(0, 0, 0, 0, true), key(1500, 255, 128, 1, true)]).unwrap();
    assert_eq!(
        breathe.colour_at(749, 0, 0),
        Rgb {
            r: 127,
            g: 63,
            b: 0
        }
    );
    assert_eq!(
        breathe.colour_at(1501, 0, 0),
        Rgb {
            r: 254,
            g: 127,
            b: 0
        }
    );
    // Before the first keyframe the last one holds, fading into the first.
    let late = Timeline::new(
        1000,
        &[key(200, 0, 0, 255, false), key(700, 0, 255, 0, true)],
    )
    .unwrap();
    assert_eq!(late.colour_at(0, 0, 0), Rgb { r: 0, g: 255, b: 0 });
    assert_eq!(
        late.colour_at(450, 0, 0),
        Rgb {
            r: 0,
            g: 127,
            b: 127
        }
    );
}

#[test]
fn a_timeline_that_breaks_a_rule_is_not_made() {
    let k = |at| key(at, 1, 2, 3, false);
    assert!(Timeline::new(0, &[k(0)]).is_none(), "period 0");
    assert!(Timeline::new(10, &[]).is_none(), "no keyframe");
    assert!(Timeline::new(10, &[k(10)]).is_none(), "at the period");
    assert!(Timeline::new(10, &[k(3), k(3)]).is_none(), "not after");
    assert!(Timeline::new(10, &[k(4), k(3)]).is_none(), "going back");
    assert_eq!(MAX_KEYFRAMES, 8);
    let nine: Vec<Keyframe> = (0..9).map(k).collect();
    assert!(Timeline::new(100, &nine).is_none(), "nine keyframes");
    assert!(Timeline::new(100, &nine[..8]).is_some());
    assert!(Timeline::new(1, &[k(0)]).is_some());
    assert!(Timeline::new(65535, &[k(65534)]).is_some());
}

#[test]
fn a_timeline_says_what_it_was_made_of() {
    let keys = [key(0, 1, 2, 3, true), key(7, 4, 5, 6, false)];
    let t = Timeline::new(9, &keys).unwrap();
    assert_eq!(t.period(), 9);
    assert_eq!(t.keyframes(), &keys);
}

#[test]
fn no_time_start_or_phase_makes_the_evaluator_panic() {
    let ends = [0, 1, 0x7fff_ffff, 0x8000_0000, 0x8000_0001, u32::MAX];
    let timelines = [
        Timeline::new(1, &[key(0, 255, 255, 255, true)]).unwrap(),
        Timeline::new(
            65535,
            &[key(0, 255, 0, 9, true), key(65534, 0, 255, 0, true)],
        )
        .unwrap(),
    ];
    for t in &timelines {
        for bus in ends {
            for start in ends {
                for phase in [0, 1, 65534, 65535] {
                    assert!(t.position(bus, start, phase) < u32::from(t.period()));
                    let _ = t.colour_at(bus, start, phase);
                }
            }
        }
    }
}
