use mh_core::{Applied, Device, Identity, Leds, Orientation, FRAME_MS, TILT_REPEAT_MS};
use mh_lighting::{Lighting, Rgb};
use mh_protocol::{tilt_report, Ignored, Image, Unit, FEATURE_LEN, REPORT_LEN, VERSION};

/// The frame number a host that began at 0 sends at millisecond `t`.
fn fr(t: u32) -> u16 {
    (t & 0x7ff) as u16
}

const SERIAL: &[u8] = b"TESTSERIAL0000000001";
const CONFIG: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
const DARK: Rgb = Rgb { r: 0, g: 0, b: 0 };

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

fn frame() -> [Rgb; 22] {
    [Rgb { r: 9, g: 9, b: 9 }; 22]
}

/// A 64-byte output report starting with `head`, zero filled.
fn report(head: &[u8]) -> [u8; REPORT_LEN] {
    let mut r = [0u8; REPORT_LEN];
    r[..head.len()].copy_from_slice(head);
    r
}

/// The host sends a packet every millisecond from `from` to `to` inclusive.
fn alive(d: &mut Device<22, 1>, from: u32, to: u32) {
    for t in from..=to {
        d.sof(t, fr(t));
    }
}

/// A fresh Base, with the host there at `t`: the frame it draws at once.
fn drawn_at(d: &mut Device<22, 1>, t: u32) -> [Rgb; 22] {
    d.sof(t, fr(t));
    let mut f = frame();
    assert_eq!(d.poll(t, &mut f), Leds::Draw);
    f
}

fn feature_head(d: &Device<22, 1>, id: u8) -> [u8; 3] {
    let f = d.feature(id);
    [f[0], f[1], f[2]]
}

#[test]
fn the_base_has_the_led_and_light_counts_of_its_unit() {
    fn counts<const N: usize, const L: usize>(_: &Device<N, L>) -> (usize, usize) {
        (N, L)
    }
    let d = Device::base(identity());
    assert_eq!(counts(&d), (Unit::Base.leds(), Unit::Base.lights()));
}

#[test]
fn power_up_asks_for_one_black_frame() {
    let mut d = Device::base(identity());
    let mut f = frame();
    assert_eq!(d.poll(0, &mut f), Leds::Black);
    assert_eq!(f, [Rgb::default(); 22]);
    f = frame();
    assert_eq!(d.poll(5, &mut f), Leds::Hold);
    assert_eq!(f, frame()); // Hold leaves the buffer alone
}

#[test]
fn the_first_packet_brings_a_frame_at_once_then_one_at_every_bus_time_divisible_by_20() {
    assert_eq!(FRAME_MS, 20);
    let mut d = Device::base(identity());
    let mut f = frame();
    assert_eq!(d.poll(0, &mut f), Leds::Black);
    d.sof(10, fr(10));
    assert_eq!(d.poll(10, &mut f), Leds::Draw);
    // Bus time counts from the first frame number seen, 10, so the frames
    // after the first are due at 20, 40 and so on.
    for t in 11..=45 {
        d.sof(t, fr(t));
        let want = if t % 20 == 0 { Leds::Draw } else { Leds::Hold };
        assert_eq!(d.poll(t, &mut f), want, "at {t}");
    }
}

#[test]
fn a_silent_host_gets_one_black_frame_and_then_nothing() {
    let mut d = Device::base(identity());
    let mut f = frame();
    for t in 10..=50 {
        d.sof(t, fr(t));
        d.poll(t, &mut f);
    }
    assert_ne!(d.poll(149, &mut f), Leds::Black);
    f = frame();
    assert_eq!(d.poll(150, &mut f), Leds::Black);
    assert_eq!(f, [DARK; 22]);
    for t in 151..6000 {
        f = frame();
        assert_eq!(d.poll(t, &mut f), Leds::Hold, "at {t}");
        assert_eq!(f, frame(), "at {t}");
    }
    d.sof(6000, fr(6000));
    assert_eq!(d.poll(6000, &mut f), Leds::Draw);
}

#[test]
fn a_host_that_returns_at_once_gets_a_frame_and_a_second_silence_a_second_black_one() {
    let mut d = Device::base(identity());
    let mut f = frame();
    alive(&mut d, 10, 50);
    assert_eq!(d.poll(50, &mut f), Leds::Draw);
    assert_eq!(d.poll(149, &mut f), Leds::Draw);
    f = frame();
    assert_eq!(d.poll(150, &mut f), Leds::Black);
    assert_eq!(f, [DARK; 22]);
    // Back only 2 ms after the last Draw: still a frame at once.
    d.sof(151, fr(151));
    f = frame();
    assert_eq!(d.poll(151, &mut f), Leds::Draw);
    assert_ne!(f, frame());
    // No more packets: another Black frame, once.
    f = frame();
    assert_eq!(d.poll(251, &mut f), Leds::Black);
    assert_eq!(f, [DARK; 22]);
    f = frame();
    assert_eq!(d.poll(252, &mut f), Leds::Hold);
    assert_eq!(f, frame());
}

#[test]
fn static_colour_fills_the_strip_and_brightness_scales_it() {
    let mut d = Device::base(identity());
    assert_eq!(
        d.output_report(&report(&[2, 0x2c, 0, 0, 1, 0])),
        Ok(Applied::Lighting)
    );
    assert_eq!(
        d.output_report(&report(&[2, 0x2d, 0, 0, 0x0a, 0x14, 0x1e, 0])),
        Ok(Applied::Lighting)
    );
    assert_eq!(
        drawn_at(&mut d, 100),
        [Rgb {
            r: 10,
            g: 20,
            b: 30
        }; 22]
    );
    assert_eq!(
        d.output_report(&report(&[2, 0x2e, 0, 0, 0x32])),
        Ok(Applied::Lighting)
    );
    d.sof(200, fr(200));
    let mut f = frame();
    assert_eq!(d.poll(200, &mut f), Leds::Draw);
    assert_eq!(f, [Rgb { r: 5, g: 10, b: 15 }; 22]);
}

#[test]
fn ff_means_every_light() {
    let mut d = Device::base(identity());
    d.output_report(&report(&[2, 0x2d, 0, 0, 1, 2, 3])).unwrap();
    assert_eq!(
        d.output_report(&report(&[2, 0x2c, 0, 0xff, 1])),
        Ok(Applied::Lighting)
    );
    assert_eq!(feature_head(&d, 0x34), [0x34, 1, 1]);
    assert_eq!(drawn_at(&mut d, 100), [Rgb { r: 1, g: 2, b: 3 }; 22]);
    assert_eq!(
        d.output_report(&report(&[2, 0x2e, 0, 0xff, 40])),
        Ok(Applied::Lighting)
    );
    assert_eq!(feature_head(&d, 0x32), [0x32, 1, 40]);
    // an index past the Base's one Light is still refused
    assert_eq!(
        d.output_report(&report(&[2, 0x2c, 0, 1, 1])),
        Err(Ignored::BadIndex)
    );
}

#[test]
#[allow(clippy::single_range_in_vec_init)] // one Light, LEDs 0..22
fn streamed_colours_set_just_those_leds_and_the_rest_keep_the_lights_effect() {
    let mut d = Device::base(identity());
    assert_eq!(feature_head(&d, 0x34), [0x34, 1, 9]);
    let r = report(&[2, 0x80, 2, 2, 11, 12, 13, 21, 22, 23]);
    assert_eq!(d.output_report(&r), Ok(Applied::Lighting));
    // The Light still answers with its Effect, which its other LEDs show.
    assert_eq!(feature_head(&d, 0x34), [0x34, 1, 9]);
    let f = drawn_at(&mut d, 100);
    let mut want = [DARK; 22];
    Lighting::<22, 1>::new([0..22]).render(100, &mut want);
    want[2] = Rgb {
        r: 11,
        g: 12,
        b: 13,
    };
    want[3] = Rgb {
        r: 21,
        g: 22,
        b: 23,
    };
    assert_eq!(f, want);
}

#[test]
fn the_most_leds_one_report_carries_and_the_last_led_alone() {
    let mut d = Device::base(identity());
    d.output_report(&report(&[2, 0x2c, 0, 0, 0])).unwrap(); // the Light dark
    let mut r = report(&[2, 0x80, 2, 20]);
    for i in 0..20u8 {
        r[4 + 3 * usize::from(i)] = 10 + i;
        r[5 + 3 * usize::from(i)] = 50 + i;
        r[6 + 3 * usize::from(i)] = 90 + i;
    }
    assert_eq!(d.output_report(&r), Ok(Applied::Lighting));
    let f = drawn_at(&mut d, 100);
    assert_eq!(f[0], DARK);
    assert_eq!(f[1], DARK);
    for i in 0..20u8 {
        let want = Rgb {
            r: 10 + i,
            g: 50 + i,
            b: 90 + i,
        };
        assert_eq!(f[2 + usize::from(i)], want, "LED {}", 2 + i);
    }

    let mut d = Device::base(identity());
    d.output_report(&report(&[2, 0x2c, 0, 0, 0])).unwrap();
    assert_eq!(
        d.output_report(&report(&[2, 0x80, 21, 1, 7, 8, 9])),
        Ok(Applied::Lighting)
    );
    let f = drawn_at(&mut d, 100);
    let mut want = [DARK; 22];
    want[21] = Rgb { r: 7, g: 8, b: 9 };
    assert_eq!(f, want);
}

#[test]
fn speed_reports_are_applied() {
    let mut slow = Device::base(identity());
    let mut fast = Device::base(identity());
    assert_eq!(
        slow.output_report(&report(&[2, 0x30, 0])),
        Ok(Applied::Lighting)
    );
    assert_eq!(
        fast.output_report(&report(&[2, 0x30, 0x64])),
        Ok(Applied::Lighting)
    );
    assert_ne!(drawn_at(&mut slow, 1234), drawn_at(&mut fast, 1234));
}

#[test]
#[allow(clippy::single_range_in_vec_init)] // one Light, LEDs 0..22
fn the_frame_is_drawn_for_the_bus_time_of_its_frame() {
    let mut d = Device::base(identity());
    let mut want = [DARK; 22];
    // Bus time counts from the frame number first seen, 57 at millisecond
    // 12 345 of a host that began at 0; the frame due then is the one at 40.
    assert_eq!(fr(12_345), 57);
    Lighting::<22, 1>::new([0..22]).render(40, &mut want);
    assert_eq!(drawn_at(&mut d, 12_345), want);
}

#[test]
fn refused_commands_change_nothing() {
    let mut d = Device::base(identity());
    d.output_report(&report(&[2, 0x2c, 0, 0, 1])).unwrap();
    let before = drawn_at(&mut d, 100);
    let head = d.feature(0x34);
    assert_eq!(d.output_report(&[2, 0x4a]), Ok(Applied::Refused(0x4a)));
    assert_eq!(
        d.output_report(&report(&[2, 0x4a, 0, 0, 1])),
        Ok(Applied::Refused(0x4a))
    );
    assert_eq!(d.feature(0x34), head);
    assert_eq!(d.feature(0x32)[..3], [0x32, 1, 100]);
    assert_eq!(drawn_at(&mut d, 200), before);
}

#[test]
fn a_report_for_another_unit_is_ignored() {
    let mut d = Device::base(identity());
    assert_eq!(
        d.output_report(&report(&[2, 0x2c, 1, 0, 1])),
        Err(Ignored::OtherTarget)
    );
    assert_eq!(feature_head(&d, 0x34), [0x34, 1, 9]); // still Rainbow
}

#[test]
fn gets_follow_the_lighting() {
    let mut d = Device::base(identity());
    assert_eq!(feature_head(&d, 0x32), [0x32, 1, 100]);
    assert_eq!(feature_head(&d, 0x34), [0x34, 1, 9]);
    d.output_report(&report(&[2, 0x2e, 0, 0, 40])).unwrap();
    d.output_report(&report(&[2, 0x2c, 0, 0, 1])).unwrap();
    assert_eq!(feature_head(&d, 0x32), [0x32, 1, 40]);
    assert_eq!(feature_head(&d, 0x34), [0x34, 1, 1]);
}

#[test]
fn gets_carry_the_identity() {
    let d = Device::base(identity());
    let mut want = [0u8; FEATURE_LEN];
    want[..6].copy_from_slice(&[0x2e, 0x0f, 1, 2, 3, 4]);
    want[6..17].copy_from_slice(VERSION);
    assert_eq!(d.feature(0x2e), want);

    let mut want = [0u8; FEATURE_LEN];
    want[..6].copy_from_slice(&[0x2d, 0x0f, 0xa1, 0xa2, 0xa3, 0xa4]);
    want[6..17].copy_from_slice(b"01.02.03.04");
    assert_eq!(d.feature(0x2d), want);

    let mut want = [0u8; FEATURE_LEN];
    want[..6].copy_from_slice(&[0x2f, 0x0f, 0xb1, 0xb2, 0xb3, 0xb4]);
    want[6..17].copy_from_slice(b"05.06.07.08");
    assert_eq!(d.feature(0x2f), want);

    let mut want = [0u8; FEATURE_LEN];
    want[..2].copy_from_slice(&[0x30, 20]);
    want[2..22].copy_from_slice(SERIAL);
    assert_eq!(d.feature(0x30), want);

    let mut want = [0u8; FEATURE_LEN];
    want[..3].copy_from_slice(&[0x31, 20, 0]);
    assert_eq!(d.feature(0x31), want);

    let mut want = [0u8; FEATURE_LEN];
    want[..2].copy_from_slice(&[0x36, 0x10]);
    want[2..18].copy_from_slice(&CONFIG);
    assert_eq!(d.feature(0x36), want);
}

#[test]
fn every_feature_id_answers_with_its_own_id() {
    let d = Device::base(identity());
    for id in 0..=255u8 {
        assert_eq!(d.feature(id)[0], id);
    }
}

#[test]
fn no_output_report_panics() {
    let mut d = Device::base(identity());
    for len in 0..=64usize {
        for b in 0..=255u8 {
            let mut r = [b; 64];
            let _ = d.output_report(&r[..len]);
            r[0] = 2;
            let _ = d.output_report(&r[..len]);
        }
    }
    for cmd in 0..=255u8 {
        let mut r = [0xff; 64];
        r[0] = 2;
        r[1] = cmd;
        let _ = d.output_report(&r);
    }
    let mut f = frame();
    d.sof(1, fr(1));
    d.poll(1, &mut f);
    for id in 0..=255u8 {
        assert_eq!(d.feature(id)[0], id);
    }
}

#[test]
fn tilt_is_reported_on_change() {
    let mut d = Device::base(identity());
    assert_eq!(d.input_report(), None);
    assert_eq!(d.feature(0x35), {
        let mut z = [0u8; FEATURE_LEN];
        z[0] = 0x35;
        z
    });
    d.set_orientation(Orientation::Horizontal);
    assert_eq!(d.input_report(), Some(tilt_report(1)));
    assert_eq!(d.input_report(), None);
    assert_eq!(d.feature(0x35)[2], 1);
    d.set_orientation(Orientation::Horizontal);
    assert_eq!(d.input_report(), None);
    d.set_orientation(Orientation::Vertical);
    assert_eq!(d.input_report(), Some(tilt_report(0)));
    assert_eq!(d.feature(0x35)[2], 0);
}

#[test]
fn tilt_is_repeated_twice_a_second_while_the_host_is_there() {
    assert_eq!(TILT_REPEAT_MS, 500);
    let mut d = Device::base(identity());
    let mut f = frame();
    d.sof(1000, fr(1000));
    d.set_orientation(Orientation::Horizontal);
    assert_eq!(d.input_report(), Some(tilt_report(1)));
    let mut times = [0u32; 64];
    let mut n = 0;
    for t in 1000..=11_000u32 {
        d.sof(t, fr(t));
        d.poll(t, &mut f);
        if let Some(r) = d.input_report() {
            assert_eq!(r, tilt_report(1));
            times[n] = t;
            n += 1;
        }
    }
    assert!(n == 20 || n == 21, "{n} reports");
    // The first poll with the link Up queued one at once, then every 500 ms.
    assert_eq!(times[0], 1000);
    for w in times[..n].windows(2) {
        assert_eq!(w[1] - w[0], 500);
    }
}

#[test]
fn no_tilt_reports_while_the_host_is_gone() {
    let mut d = Device::base(identity());
    let mut f = frame();
    d.set_orientation(Orientation::Vertical);
    assert_eq!(d.input_report(), Some(tilt_report(0)));
    for t in 0..10_000u32 {
        d.poll(t, &mut f);
        assert_eq!(d.input_report(), None, "at {t}");
    }
    d.sof(10_000, fr(10_000));
    d.poll(10_000, &mut f);
    assert_eq!(d.input_report(), Some(tilt_report(0)));
    assert_eq!(d.input_report(), None);
}

#[test]
fn the_tilt_repeat_starts_afresh_when_the_host_comes_back() {
    let mut d = Device::base(identity());
    let mut f = frame();
    d.set_orientation(Orientation::Horizontal);
    d.input_report();
    d.sof(1000, fr(1000));
    d.poll(1000, &mut f);
    assert!(d.input_report().is_some());
    // the host leaves at 1000, and returns at 1200, well inside one repeat period
    d.poll(1150, &mut f); // Down
    d.sof(1200, fr(1200));
    d.poll(1200, &mut f);
    assert!(d.input_report().is_some());
}

#[test]
fn no_tilt_reports_before_an_orientation_is_known() {
    let mut d = Device::base(identity());
    let mut f = frame();
    for t in 0..2000u32 {
        d.sof(t, fr(t));
        d.poll(t, &mut f);
        assert_eq!(d.input_report(), None);
    }
}

#[test]
fn reports_never_pile_up() {
    let mut d = Device::base(identity());
    let mut f = frame();
    d.set_orientation(Orientation::Horizontal);
    d.set_orientation(Orientation::Vertical);
    for t in 0..2000u32 {
        d.sof(t, fr(t));
        d.poll(t, &mut f);
    }
    assert_eq!(d.input_report(), Some(tilt_report(0)));
    assert_eq!(d.input_report(), None);
}

#[test]
fn pacing_survives_the_clock_wrapping() {
    let mut d = Device::base(identity());
    let mut f = frame();
    // The unit's own clock wraps; the frame number runs on, from 2042.
    let start = u32::MAX - 5;
    assert_eq!(fr(start), 2042);
    d.sof(start, fr(start));
    assert_eq!(d.poll(start, &mut f), Leds::Draw);
    for dt in 1..=60u32 {
        let t = start.wrapping_add(dt);
        d.sof(t, fr(t));
        // Frames are due at bus times 2060, 2080 and 2100.
        let want = if (2042 + dt) % 20 == 0 {
            Leds::Draw
        } else {
            Leds::Hold
        };
        assert_eq!(d.poll(t, &mut f), want, "dt {dt}");
    }
}

#[test]
fn the_tilt_repeat_survives_the_clock_wrapping() {
    let mut d = Device::base(identity());
    let mut f = frame();
    d.set_orientation(Orientation::Horizontal);
    d.input_report();
    let start = u32::MAX - 100;
    let mut n = 0;
    for dt in 0..=1000u32 {
        let t = start.wrapping_add(dt);
        d.sof(t, fr(t));
        d.poll(t, &mut f);
        if d.input_report().is_some() {
            n += 1;
        }
    }
    assert_eq!(n, 3); // at dt 0, 500 and 1000
}
