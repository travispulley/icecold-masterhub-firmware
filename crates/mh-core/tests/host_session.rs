//! One session of every LED its own, recorded on the host's side, played to
//! the Base: it must take every report, answer every `82` with the same
//! bytes, and draw the same frames in the same milliseconds.
//!
//! `vectors/host-session.json` was made by a host project's simulated unit
//! and its own report builders, both written from `docs/per-led.md` and not
//! from this code, so the two sides are checked against each other here.

use mh_core::{Applied, Device, Identity, Leds};
use mh_lighting::Rgb;
use mh_protocol::{Image, REPORT_LEN};
use serde_json::Value;

fn bytes(hex: &str) -> Vec<u8> {
    (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

#[test]
fn the_base_plays_the_hosts_session_as_the_host_expects() {
    let file: Value = serde_json::from_str(include_str!("vectors/host-session.json")).unwrap();
    assert_eq!(file["leds"], 22);
    let skew = u32::try_from(file["skew"].as_u64().unwrap()).unwrap();
    let total = u32::try_from(file["milliseconds"].as_u64().unwrap()).unwrap();
    let mut steps = file["steps"].as_array().unwrap().iter().peekable();

    let mut d = Device::base(Identity {
        loader: Image::default(),
        backup: Image::default(),
        crc: [0; 4],
        serial: b"TESTSERIAL0000000001",
        device_info: 20,
        config: &[0; 16],
    });
    // The Light dark, so that an LED on its Light's Effect is dark and
    // nothing drawn comes near the drive limit.
    let mut off = [0u8; REPORT_LEN];
    off[..5].copy_from_slice(&[2, 0x2c, 0, 0, 0]);
    d.output_report(&off).unwrap();

    // The unit's own clock has nothing to do with the host's.
    let local = 0xffff_f000u32;
    let (mut frames, mut reports, mut replies) = (0, 0, 0);
    for ms in 0..total {
        d.sof(local.wrapping_add(ms), ((ms + skew) & 0x7ff) as u16);
        let mut f = [Rgb::default(); 22];
        let leds = d.poll(local.wrapping_add(ms), &mut f);
        let step = steps.next_if(|s| s["ms"] == ms);
        let frame = step.and_then(|s| s["frame"].as_str());
        assert_ne!(leds, Leds::Black, "at {ms}");
        assert_eq!(leds == Leds::Draw, frame.is_some(), "a frame at {ms}");
        if let Some(frame) = frame {
            frames += 1;
            for (led, got) in f.iter().enumerate() {
                let want = match &frame[6 * led..6 * led + 6] {
                    "------" => Rgb::default(),
                    hex => {
                        let c = bytes(hex);
                        Rgb {
                            r: c[0],
                            g: c[1],
                            b: c[2],
                        }
                    }
                };
                assert_eq!(*got, want, "LED {led} at {ms}");
            }
        }
        for r in step
            .and_then(|s| s["reports"].as_array())
            .into_iter()
            .flatten()
        {
            reports += 1;
            let out = bytes(r["out"].as_str().unwrap());
            let applied = d.output_report(&out);
            match r["in"].as_str() {
                Some(reply) => {
                    replies += 1;
                    assert_eq!(applied, Ok(Applied::BusTime), "at {ms}");
                    let got = d.input_report().expect("a reply");
                    assert_eq!(got.to_vec(), bytes(reply), "the reply at {ms}");
                }
                None => assert_eq!(applied, Ok(Applied::Lighting), "at {ms}"),
            }
            assert_eq!(d.input_report(), None, "at {ms}");
        }
    }
    assert!(steps.next().is_none(), "every step was played");
    assert_eq!((frames, reports, replies), (340, 53, 23));
}
