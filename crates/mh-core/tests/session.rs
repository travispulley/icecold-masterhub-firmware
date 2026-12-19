//! A Base's whole life as a host sees it, from power-up to the cable coming
//! out and going back in, through the public API of the core only.

use mh_core::{
    decode_sample, Applied, Device, Identity, Leds, Orientation, Tilt, TiltConfig, FRAME_MS,
    TILT_REPEAT_MS, USB_SILENCE_MS,
};
use mh_lighting::{encode, limit, vendor_budget, wire_len, Lighting, Rgb, WIRE_BYTES_PER_LED};
use mh_protocol::{accel_report, tilt_report, Image, FEATURE_LEN, REPORT_LEN, VERSION};

/// The frame number a host that began at 0 sends at millisecond `t`.
fn fr(t: u32) -> u16 {
    (t & 0x7ff) as u16
}

const SERIAL: &[u8] = b"TESTSERIAL0000000001";
const CONFIG: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
const DARK: Rgb = Rgb { r: 0, g: 0, b: 0 };
/// What the frame buffer holds before a poll that must leave it alone.
const SENTINEL: Rgb = Rgb { r: 9, g: 9, b: 9 };
/// A sample that reads Horizontal: most of gravity is on Z, and the rest is
/// along X (the Base leaning back on its stand, as base.md infers it).
const LEANING_HORIZONTAL: [i16; 3] = [200, 10, 990];
/// The same sample as the sensor's six data bytes: X, Y, Z, each low byte
/// first, the 12 bits at the top of each pair, and every new-data bit set.
const LEANING_HORIZONTAL_RAW: [u8; 6] = [0x81, 0x0c, 0xa1, 0x00, 0xe1, 0x3d];
/// The LED bytes for a 0 bit and a 1 bit, as `docs/lighting.md` gives them.
const ZERO: u8 = 0xc0;
const ONE: u8 = 0xfc;

fn identity() -> Identity<'static> {
    Identity {
        loader: Image {
            crc: [0xa1, 0xa2, 0xa3, 0xa4],
            version: b"01.02.03.04",
        },
        backup: Image {
            crc: [0xb1, 0xb2, 0xb3, 0xb4],
            version: b"05.06.07.08",
        },
        crc: [1, 2, 3, 4],
        serial: SERIAL,
        device_info: 20,
        config: &CONFIG,
    }
}

/// A 64-byte output report starting with `head`, zero filled.
fn report(head: &[u8]) -> [u8; REPORT_LEN] {
    let mut r = [0u8; REPORT_LEN];
    r[..head.len()].copy_from_slice(head);
    r
}

/// A 32-byte reply starting with `head`, zero filled.
fn reply(head: &[u8]) -> [u8; FEATURE_LEN] {
    let mut r = [0u8; FEATURE_LEN];
    r[..head.len()].copy_from_slice(head);
    r
}

/// One millisecond with the host there: its packet, then the main loop's poll.
fn tick(d: &mut Device<22, 1>, t: u32, f: &mut [Rgb; 22]) -> Leds {
    d.sof(t, fr(t));
    d.poll(t, f)
}

/// The Base's Lighting at power-up: one Light that owns LEDs 0..22.
#[allow(clippy::single_range_in_vec_init)] // one Light, LEDs 0..22
fn base_lighting() -> Lighting<22, 1> {
    Lighting::new([0..22])
}

/// The eight bytes a channel is sent as, most significant bit first.
fn channel_bytes(v: u8) -> [u8; 8] {
    core::array::from_fn(|i| if v & (0x80 >> i) != 0 { ONE } else { ZERO })
}

#[test]
fn a_host_session_from_plug_in_to_unplug() {
    let mut d = Device::base(identity());
    let mut f = [SENTINEL; 22];

    // 1. Power-up, no host: one black frame, then nothing.
    assert_eq!(d.poll(0, &mut f), Leds::Black);
    assert_eq!(f, [DARK; 22]);
    for t in 1..=500 {
        f = [SENTINEL; 22];
        assert_eq!(d.poll(t, &mut f), Leds::Hold, "at {t}");
        assert_eq!(f, [SENTINEL; 22], "at {t}");
        assert_eq!(d.input_report(), None, "at {t}");
    }

    // 2. The host arrives and reads what it reads on connecting.
    let mut t = 1000;
    assert_eq!(tick(&mut d, t, &mut f), Leds::Draw);
    let mut rainbow = [DARK; 22];
    base_lighting().render(t, &mut rainbow);
    assert_eq!(f, rainbow); // Rainbow from the first frame
    assert_eq!(d.feature(0x31), reply(&[0x31, 20, 0]));
    let version = d.feature(0x2e);
    assert_eq!(version[..6], [0x2e, 0x0f, 1, 2, 3, 4]);
    assert_eq!(&version[6..17], VERSION);
    assert_eq!(version[6], b'9'); // open firmware
    assert_eq!(version[17..], [0; FEATURE_LEN - 17]);
    let mut serial_reply = reply(&[0x30, 20]);
    serial_reply[2..22].copy_from_slice(SERIAL);
    assert_eq!(d.feature(0x30), serial_reply);
    assert_eq!(d.feature(0x32), reply(&[0x32, 1, 100]));
    assert_eq!(d.feature(0x34), reply(&[0x34, 1, 9])); // Rainbow
    assert_eq!(d.feature(0x35), reply(&[0x35, 0, 0])); // nothing decided yet
    assert_eq!(d.input_report(), None); // and nothing sent at connecting

    // 3. The sensor settles: the tilt report goes out, then twice a second.
    // Every sample comes from the sensor's bytes, through `decode_sample`.
    assert_eq!(decode_sample(LEANING_HORIZONTAL_RAW), LEANING_HORIZONTAL);
    let first_sample_at = 1010; // the first multiple of 10 ms after 1000
    let mut tilt = Tilt::new(TiltConfig::DEFAULT);
    let mut tilt_times = [0u32; 16];
    let mut tilt_count = 0;
    let mut settled_at = None;
    while t < 1000 + 3000 {
        t += 1;
        d.sof(t, fr(t));
        if t % 10 == 0 {
            if let Some(o) = tilt.sample(t, decode_sample(LEANING_HORIZONTAL_RAW)) {
                assert_eq!(o, Orientation::Horizontal);
                assert_eq!(settled_at, None, "settles once");
                settled_at = Some(t);
                d.set_orientation(o);
            }
        }
        d.poll(t, &mut f);
        if let Some(r) = d.input_report() {
            assert_eq!(r, tilt_report(1));
            tilt_times[tilt_count] = t;
            tilt_count += 1;
        }
    }
    let settled_at = settled_at.expect("the sensor settled");
    assert_eq!(settled_at - first_sample_at, 200); // 200 ms after the first sample
    assert_eq!(tilt_times[0], settled_at); // at once
    assert!(tilt_count >= 5);
    for pair in tilt_times[..tilt_count].windows(2) {
        assert_eq!(pair[1] - pair[0], TILT_REPEAT_MS);
    }
    assert_eq!(d.feature(0x35), reply(&[0x35, 0, 1]));

    // 4. The host sets Static, a colour and a brightness for every Light.
    // White at full brightness is over the drive limit: the frame is scaled
    // down, all channels alike, to within `vendor_budget(22)`.
    for r in [
        report(&[2, 0x2c, 0, 0xff, 1]),
        report(&[2, 0x2d, 0, 0xff, 255, 255, 255]),
        report(&[2, 0x2e, 0, 0xff, 100]),
    ] {
        assert_eq!(d.output_report(&r), Ok(Applied::Lighting));
    }
    let limited = loop {
        t += 1;
        if tick(&mut d, t, &mut f) == Leds::Draw {
            break f;
        }
    };
    let grey = limited[0];
    assert_eq!(limited, [grey; 22]);
    assert_eq!((grey.r, grey.b), (grey.g, grey.g));
    assert!((100..255).contains(&grey.g), "grey is {}", grey.g);
    let sum: u32 = limited
        .iter()
        .map(|c| u32::from(c.r) + u32::from(c.g) + u32::from(c.b))
        .sum();
    assert!(sum <= vendor_budget(22), "sum {sum}");
    // Now the colour that was asked for, at half brightness.
    for r in [
        report(&[2, 0x2d, 0, 0xff, 32, 128, 200]),
        report(&[2, 0x2e, 0, 0xff, 50]),
    ] {
        assert_eq!(d.output_report(&r), Ok(Applied::Lighting));
    }
    assert_eq!(d.feature(0x34), reply(&[0x34, 1, 1]));
    assert_eq!(d.feature(0x32), reply(&[0x32, 1, 50]));
    let drawn = loop {
        t += 1;
        if tick(&mut d, t, &mut f) == Leds::Draw {
            break f;
        }
    };
    let colour = Rgb {
        r: 16,
        g: 64,
        b: 100,
    }; // half of what was asked
    assert_eq!(drawn, [colour; 22]);
    let mut wire = [0xaa; 600];
    assert_eq!(encode(&drawn, &mut wire), wire_len(22));
    assert_eq!(wire_len(22), 22 * WIRE_BYTES_PER_LED + 1);
    for led in 0..22 {
        let at = led * WIRE_BYTES_PER_LED;
        assert_eq!(wire[at..at + 8], channel_bytes(64), "green of LED {led}");
        assert_eq!(wire[at + 8..at + 16], channel_bytes(16), "red of LED {led}");
        assert_eq!(
            wire[at + 16..at + 24],
            channel_bytes(100),
            "blue of LED {led}"
        );
    }
    assert_eq!(wire[wire_len(22) - 1], 0);
    assert_eq!(wire[wire_len(22)], 0xaa); // nothing written past it

    // 5. The host writes three LEDs; the next frame shows them, and the
    // other LEDs keep the Light's Effect.
    let three = [(11, 12, 13), (21, 22, 23), (31, 32, 33)];
    let mut r = report(&[2, 0x80, 5, 3]);
    for (i, (red, green, blue)) in three.into_iter().enumerate() {
        r[4 + 3 * i..7 + 3 * i].copy_from_slice(&[red, green, blue]);
    }
    assert_eq!(d.output_report(&r), Ok(Applied::Lighting));
    assert_eq!(d.feature(0x34), reply(&[0x34, 1, 1])); // the Effect it had
    let shown = loop {
        t += 1;
        if tick(&mut d, t, &mut f) == Leds::Draw {
            break f;
        }
    };
    let mut want = [colour; 22];
    for (i, (r, g, b)) in three.into_iter().enumerate() {
        // brightness 50 still applies to what was written
        want[5 + i] = Rgb {
            r: r / 2,
            g: g / 2,
            b: b / 2,
        };
    }
    assert_eq!(shown, want);

    // 6. Thirty seconds of Rainbow at the default speed. The three LEDs are
    // given back to their Light first (`84`, then a commit now): an Effect
    // set on the Light takes no LED from a stream.
    for r in [
        report(&[2, 0x84, 0, 22, 0]),
        report(&[2, 0x85, 1]),
        report(&[2, 0x2c, 0, 0xff, 9]),
        report(&[2, 0x2e, 0, 0xff, 100]),
    ] {
        assert_eq!(d.output_report(&r), Ok(Applied::Lighting));
    }
    let start = t + 1;
    let mut draws = 0u32;
    let mut last_draw = None;
    let mut first = None;
    let mut differing = 0;
    let mut tilts = 0;
    while t < start + 30_000 {
        t += 1;
        let leds = tick(&mut d, t, &mut f);
        if let Some(r) = d.input_report() {
            assert_eq!(r, tilt_report(1));
            tilts += 1;
        }
        if leds == Leds::Draw {
            if let Some(at) = last_draw {
                assert_eq!(t - at, FRAME_MS);
            }
            last_draw = Some(t);
            draws += 1;
            let mut limited = f;
            limit(&mut limited, vendor_budget(22));
            assert_eq!(limited, f, "frame at {t} is over the limit");
            match first {
                None => first = Some(f),
                Some(g) if g != f => differing += 1,
                _ => {}
            }
        }
    }
    assert_eq!(draws, 30_000 / FRAME_MS); // one every 20 ms, none missed
    assert!(differing > draws / 2, "the Rainbow turns");
    assert!((59..=61).contains(&tilts), "{tilts} tilt reports in 30 s"); // twice a second

    // 7. The host goes silent: one black frame, then nothing for a minute.
    let last_sof = t;
    f = [SENTINEL; 22];
    for now in last_sof + 1..last_sof + USB_SILENCE_MS {
        // Still counted as there: the frames go on until the silence is 100 ms.
        assert_ne!(d.poll(now, &mut f), Leds::Black, "at {now}");
        if let Some(r) = d.input_report() {
            assert_eq!(r, tilt_report(1));
        }
    }
    assert_eq!(d.poll(last_sof + USB_SILENCE_MS, &mut f), Leds::Black);
    assert_eq!(f, [DARK; 22]);
    f = [SENTINEL; 22];
    for now in last_sof + USB_SILENCE_MS + 1..=last_sof + 60_000 {
        assert_eq!(d.poll(now, &mut f), Leds::Hold, "at {now}");
        assert_eq!(d.input_report(), None, "at {now}");
    }
    assert_eq!(f, [SENTINEL; 22]);

    // 8. The host comes back: a frame and a tilt report at once.
    let back = last_sof + 60_001;
    d.sof(back, fr(back));
    assert_eq!(d.poll(back, &mut f), Leds::Draw);
    // The Lighting the host left: Rainbow at brightness 100, with the colour
    // set in step 4.
    let mut left = base_lighting();
    left.set_colour(
        0,
        Rgb {
            r: 32,
            g: 128,
            b: 200,
        },
    );
    let mut rainbow = [DARK; 22];
    // Bus time was the frame number's all along (the host began at 0 and the
    // unit first saw frame 1000 at millisecond 1000), and it counted on from
    // the frame number through the silence: by 60 001 modulo 2048.
    let bus = last_sof + 60_001 % 2048;
    assert_eq!(bus & 0x7ff, u32::from(fr(back)));
    left.render(bus - bus % FRAME_MS, &mut rainbow);
    assert_eq!(f, rainbow);
    assert_eq!(d.input_report(), Some(tilt_report(1)));
    assert_eq!(d.input_report(), None);
}

#[test]
fn a_host_levels_the_base() {
    const RATES: [u16; 2] = [31, 250];
    let sample = |n: i16| [n, 2 * n, 1024 - n];
    let mut d = Device::base(identity()).with_accel_rates(&RATES);
    let mut f = [SENTINEL; 22];

    // The link is up.
    let mut t = 1000;
    assert_eq!(tick(&mut d, t, &mut f), Leds::Draw);

    // One sample, outside any stream.
    assert_eq!(d.output_report(&report(&[2, 0x81, 2])), Ok(Applied::Accel));
    assert_eq!(d.accel_rate(), None);
    d.accel_sample(sample(1));
    d.accel_sample(sample(2)); // not wanted
    assert_eq!(d.input_report(), Some(accel_report(0, 0, &[sample(1)])));
    assert_eq!(d.input_report(), None);

    // A stream at a wish of 100 runs at 31, the nearest rate below.
    assert_eq!(
        d.output_report(&report(&[2, 0x81, 1, 100, 0])),
        Ok(Applied::Accel)
    );
    assert_eq!(d.accel_rate(), Some(31));
    // Twenty samples, a report after every fifth.
    for (i, first) in [0u16, 5, 10, 15].into_iter().enumerate() {
        let five: [[i16; 3]; 5] = core::array::from_fn(|k| sample(10 * (i * 5 + k) as i16));
        for x in five {
            t += 1;
            tick(&mut d, t, &mut f);
            d.accel_sample(x);
        }
        assert_eq!(d.input_report(), Some(accel_report(first, 31, &five)));
        assert_eq!(d.input_report(), None);
    }

    // The cable comes out: the stream ends with the link.
    d.accel_sample(sample(99));
    let last_sof = t;
    assert_eq!(d.poll(last_sof + USB_SILENCE_MS, &mut f), Leds::Black);
    assert_eq!(d.accel_rate(), None);
    assert_eq!(d.input_report(), None);

    // It goes back in: no stream report until the host asks again.
    t = last_sof + 5000;
    assert_eq!(tick(&mut d, t, &mut f), Leds::Draw);
    d.accel_sample(sample(100));
    assert_eq!(d.input_report(), None);
    assert_eq!(
        d.output_report(&report(&[2, 0x81, 1, 250, 0])),
        Ok(Applied::Accel)
    );
    assert_eq!(d.accel_rate(), Some(250));
    d.accel_sample(sample(101));
    assert_eq!(d.input_report(), Some(accel_report(0, 250, &[sample(101)])));
}
