//! The accelerometer stream: `AccelStream` on its own, then wired into
//! `Device`.

use mh_core::{
    AccelStream, Applied, Device, Identity, Leds, Orientation, TILT_REPEAT_MS, USB_SILENCE_MS,
};
use mh_lighting::Rgb;
use mh_protocol::{
    accel_report, tilt_report, AccelRequest, Ignored, Image, ACCEL_SAMPLES_PER_REPORT, REPORT_LEN,
};

/// The frame number a host that began at 0 sends at millisecond `t`.
fn fr(t: u32) -> u16 {
    (t & 0x7ff) as u16
}

/// The rates the sensor driver can run, unsorted, with a zero in it.
const RATES: [u16; 4] = [250, 0, 31, 1000];

fn stream() -> AccelStream<'static> {
    AccelStream::new(&RATES)
}

/// A sample that tells its own number.
fn s(n: i16) -> [i16; 3] {
    [n, -n, n.wrapping_mul(3)]
}

fn want(rate: u16) -> AccelRequest {
    AccelRequest::Stream { rate }
}

// ---- AccelStream alone ----

#[test]
fn off_at_start_and_samples_are_ignored() {
    let mut a = stream();
    assert_eq!(a.rate(), None);
    a.sample(s(1));
    a.sample(s(2));
    assert_eq!(a.report(), None);
    assert_eq!(a.rate(), None);
}

#[test]
fn the_rate_is_the_highest_listed_not_above_the_wish() {
    for (wish, got) in [
        (1000, 1000),
        (999, 250),
        (250, 250),
        (249, 31),
        (31, 31),
        (65535, 1000),
    ] {
        let mut a = stream();
        assert!(a.request(want(wish)));
        assert_eq!(a.rate(), Some(got), "wish {wish}");
    }
}

#[test]
fn a_wish_below_every_rate_gets_the_lowest() {
    for wish in [30, 1, 0] {
        let mut a = stream();
        assert!(a.request(want(wish)));
        assert_eq!(a.rate(), Some(31), "wish {wish}");
    }
}

#[test]
fn no_usable_rate_refuses_every_request() {
    let none: [u16; 0] = [];
    let zeros = [0u16, 0];
    for rates in [&none[..], &zeros[..]] {
        let mut a = AccelStream::new(rates);
        for request in [AccelRequest::Stop, want(100), AccelRequest::Once] {
            assert!(!a.request(request), "{rates:?} {request:?}");
            assert_eq!(a.rate(), None);
            a.sample(s(1));
            assert_eq!(a.report(), None);
        }
    }
}

#[test]
fn a_slow_stream_sends_each_sample_alone_and_numbers_them() {
    let mut a = stream();
    assert!(a.request(want(31)));
    a.sample(s(10));
    assert_eq!(a.report(), Some(accel_report(0, 31, &[s(10)])));
    a.sample(s(11));
    assert_eq!(a.report(), Some(accel_report(1, 31, &[s(11)])));
    assert_eq!(a.report(), None);
}

#[test]
fn waiting_samples_go_out_together_oldest_first() {
    let mut a = stream();
    assert!(a.request(want(1000)));
    let four = [s(1), s(2), s(3), s(4)];
    for x in four {
        a.sample(x);
    }
    assert_eq!(a.report(), Some(accel_report(0, 1000, &four)));
    assert_eq!(a.report(), None);
    a.sample(s(5));
    assert_eq!(a.report(), Some(accel_report(4, 1000, &[s(5)])));
}

#[test]
fn a_tenth_waiting_sample_drops_the_oldest_and_the_number_shows_it() {
    assert_eq!(ACCEL_SAMPLES_PER_REPORT, 9);
    let mut a = stream();
    assert!(a.request(want(1000)));
    let all: [[i16; 3]; 12] = core::array::from_fn(|i| s(i as i16));
    for x in all {
        a.sample(x);
    }
    assert_eq!(a.report(), Some(accel_report(3, 1000, &all[3..])));
    assert_eq!(a.report(), None);
    a.sample(s(12));
    assert_eq!(a.report(), Some(accel_report(12, 1000, &[s(12)])));
}

#[test]
fn the_sample_number_wraps() {
    let mut a = stream();
    assert!(a.request(want(31)));
    for n in 0..=65534u16 {
        a.sample(s(1));
        let r = a.report().expect("a report for each sample");
        assert_eq!(r[4..6], n.to_le_bytes(), "number {n}");
    }
    let three = [s(7), s(8), s(9)];
    for x in three {
        a.sample(x);
    }
    assert_eq!(a.report(), Some(accel_report(65535, 31, &three)));
    a.sample(s(10));
    let r = a.report().expect("a report");
    assert_eq!(r[4..6], 2u16.to_le_bytes());
    assert_eq!(r, accel_report(2, 31, &[s(10)]));
}

#[test]
fn stream_again_starts_afresh() {
    let mut a = stream();
    assert!(a.request(want(1000)));
    for n in 0..3 {
        a.sample(s(n));
    }
    assert!(a.request(want(250)));
    assert_eq!(a.rate(), Some(250));
    assert_eq!(a.report(), None);
    a.sample(s(50));
    assert_eq!(a.report(), Some(accel_report(0, 250, &[s(50)])));
    // At the same rate too.
    a.sample(s(51));
    assert!(a.request(want(250)));
    assert_eq!(a.report(), None);
    a.sample(s(52));
    assert_eq!(a.report(), Some(accel_report(0, 250, &[s(52)])));
}

#[test]
fn stop_ends_the_stream_and_empties_the_queue() {
    let mut a = stream();
    assert!(a.request(want(1000)));
    a.sample(s(1));
    a.sample(s(2));
    assert!(a.request(AccelRequest::Stop));
    assert_eq!(a.rate(), None);
    assert_eq!(a.report(), None);
    a.sample(s(3));
    assert_eq!(a.report(), None);
    // stop() does the same.
    assert!(a.request(want(1000)));
    a.sample(s(4));
    a.stop();
    assert_eq!(a.rate(), None);
    assert_eq!(a.report(), None);
    a.sample(s(5));
    assert_eq!(a.report(), None);
}

#[test]
fn once_outside_a_stream_sends_exactly_one_sample() {
    let mut a = stream();
    assert!(a.request(AccelRequest::Once));
    assert_eq!(a.rate(), None);
    a.sample(s(1));
    a.sample(s(2));
    assert_eq!(a.rate(), None);
    assert_eq!(a.report(), Some(accel_report(0, 0, &[s(1)])));
    assert_eq!(a.report(), None);
    a.sample(s(3));
    assert_eq!(a.report(), None);
    assert_eq!(a.rate(), None);
}

#[test]
fn once_inside_a_stream_changes_nothing() {
    let mut a = stream();
    assert!(a.request(want(1000)));
    a.sample(s(1));
    assert!(a.request(AccelRequest::Once));
    assert_eq!(a.rate(), Some(1000));
    a.sample(s(2));
    assert_eq!(a.report(), Some(accel_report(0, 1000, &[s(1), s(2)])));
    // And no `Once` is left waiting for when the stream ends.
    a.stop();
    a.sample(s(3));
    assert_eq!(a.report(), None);
}

#[test]
fn a_stream_started_while_a_once_waits_forgets_it() {
    let mut a = stream();
    assert!(a.request(AccelRequest::Once));
    assert!(a.request(want(31)));
    assert!(a.request(AccelRequest::Stop));
    a.sample(s(1));
    assert_eq!(a.report(), None);
}

#[test]
fn stop_forgets_a_waiting_once() {
    let mut a = stream();
    assert!(a.request(AccelRequest::Once));
    assert!(a.request(AccelRequest::Stop));
    a.sample(s(1));
    assert_eq!(a.report(), None);
    assert!(a.request(AccelRequest::Once));
    a.stop();
    a.sample(s(2));
    assert_eq!(a.report(), None);
    assert_eq!(a.rate(), None);
}

#[test]
fn dropping_the_oldest_works_across_the_wrap() {
    let mut a = stream();
    assert!(a.request(want(31)));
    for _ in 0..=65534u16 {
        a.sample(s(1));
        assert!(a.report().is_some());
    }
    // The next numbers are 65535, 0, 1, 2 ... 10; the first three are dropped.
    let all: [[i16; 3]; 12] = core::array::from_fn(|i| s(i as i16));
    for x in all {
        a.sample(x);
    }
    assert_eq!(a.report(), Some(accel_report(2, 31, &all[3..])));
    assert_eq!(a.report(), None);
}

// ---- Wired into Device ----

const SERIAL: &[u8] = b"TESTSERIAL0000000001";
const CONFIG: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];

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

fn base() -> Device<'static, 22, 1> {
    Device::base(identity()).with_accel_rates(&RATES)
}

/// `81` mode 1 at 1000 samples a second.
const START_1000: [u8; 5] = [2, 0x81, 1, 0xe8, 0x03];

#[test]
fn the_command_is_applied_and_the_binary_can_read_the_rate() {
    let mut d = base();
    assert_eq!(d.accel_rate(), None);
    assert_eq!(
        d.output_report(&[2, 0x81, 1, 0x90, 0x01]), // wish 400
        Ok(Applied::Accel)
    );
    assert_eq!(d.accel_rate(), Some(250));
    assert_eq!(d.output_report(&[2, 0x81, 0]), Ok(Applied::Accel));
    assert_eq!(d.accel_rate(), None);
    assert_eq!(d.output_report(&[2, 0x81, 2]), Ok(Applied::Accel));
    assert_eq!(d.accel_rate(), None);
    d.accel_sample(s(1));
    assert_eq!(d.input_report(), Some(accel_report(0, 0, &[s(1)])));
}

#[test]
fn a_base_with_no_rates_does_not_know_the_command() {
    let mut d = Device::base(identity());
    for r in [
        [2, 0x81, 0, 0, 0],
        [2, 0x81, 1, 0xe8, 3],
        [2, 0x81, 2, 0, 0],
    ] {
        assert_eq!(d.output_report(&r), Err(Ignored::Unknown(0x81)), "{r:?}");
        assert_eq!(d.accel_rate(), None);
        d.accel_sample(s(1));
        assert_eq!(d.input_report(), None);
    }
}

#[test]
fn bad_81_reports_change_nothing() {
    let mut d = base();
    assert_eq!(d.output_report(&[2, 0x81, 1, 0xfa, 0]), Ok(Applied::Accel));
    d.accel_sample(s(1));
    assert_eq!(d.output_report(&[2, 0x81]), Err(Ignored::TooShort));
    assert_eq!(d.output_report(&[2, 0x81, 9]), Err(Ignored::BadMode));
    assert_eq!(d.output_report(&[2, 0x81, 1]), Err(Ignored::TooShort));
    assert_eq!(d.accel_rate(), Some(250));
    d.accel_sample(s(2));
    assert_eq!(d.input_report(), Some(accel_report(0, 250, &[s(1), s(2)])));
}

#[test]
fn a_tilt_report_goes_before_a_stream_report() {
    let mut d = base();
    assert_eq!(d.output_report(&START_1000), Ok(Applied::Accel));
    for n in 0..3 {
        d.accel_sample(s(n));
    }
    d.set_orientation(Orientation::Horizontal);
    assert_eq!(
        d.input_report(),
        Some(tilt_report(Orientation::Horizontal.wire()))
    );
    assert_eq!(
        d.input_report(),
        Some(accel_report(0, 1000, &[s(0), s(1), s(2)]))
    );
    assert_eq!(d.input_report(), None);
}

/// The times, in a run of 2 s, at which a tilt report came out of
/// `input_report`, taken every millisecond. With `streaming`, the host asks
/// for a stream at 1000 and a sample arrives every 4 ms. Also returns how many
/// stream reports came.
fn tilt_times(streaming: bool) -> (Vec<u32>, usize) {
    let tilt = tilt_report(Orientation::Vertical.wire());
    let mut d = base();
    let mut f = [Rgb::default(); 22];
    d.set_orientation(Orientation::Vertical);
    if streaming {
        assert_eq!(d.output_report(&START_1000), Ok(Applied::Accel));
    }
    let (mut times, mut streams) = (Vec::new(), 0);
    for t in 1000..3000u32 {
        d.sof(t, fr(t));
        d.poll(t, &mut f);
        if streaming && t % 4 == 0 {
            d.accel_sample(s(t as i16));
        }
        match d.input_report() {
            Some(r) if r == tilt => times.push(t),
            Some(r) => {
                assert_eq!(r[..2], [1, 0x81], "at {t}");
                streams += 1;
            }
            None => {}
        }
    }
    (times, streams)
}

#[test]
fn the_tilt_repeat_is_unchanged_while_streaming() {
    let (quiet, none) = tilt_times(false);
    let (busy, streams) = tilt_times(true);
    assert_eq!(none, 0);
    assert!(streams > 400, "{streams} stream reports");
    assert_eq!(quiet.len(), 4); // at once, then every 500 ms
    assert_eq!(quiet[0], 1000);
    assert_eq!(quiet[1] - quiet[0], TILT_REPEAT_MS);
    assert_eq!(busy, quiet);
}

#[test]
fn a_silent_host_ends_the_stream() {
    let mut d = base();
    let mut f = [Rgb::default(); 22];
    for t in 10..=50 {
        d.sof(t, fr(t));
        d.poll(t, &mut f);
    }
    assert_eq!(d.output_report(&START_1000), Ok(Applied::Accel));
    d.accel_sample(s(1));
    d.accel_sample(s(2));
    // No packet for the silence time.
    assert_ne!(d.poll(50 + USB_SILENCE_MS - 1, &mut f), Leds::Black);
    assert_eq!(d.accel_rate(), Some(1000));
    assert_eq!(d.poll(50 + USB_SILENCE_MS, &mut f), Leds::Black);
    assert_eq!(d.accel_rate(), None);
    assert_eq!(d.input_report(), None);
    // The host is back: nothing until it asks again.
    d.sof(500, fr(500));
    d.poll(500, &mut f);
    d.accel_sample(s(3));
    assert_eq!(d.accel_rate(), None);
    assert_eq!(d.input_report(), None);
    assert_eq!(d.output_report(&START_1000), Ok(Applied::Accel));
    d.accel_sample(s(4));
    assert_eq!(d.input_report(), Some(accel_report(0, 1000, &[s(4)])));
}

#[test]
fn a_silent_host_forgets_a_waiting_single_sample_request() {
    let mut d = base();
    let mut f = [Rgb::default(); 22];
    for t in 10..=50 {
        d.sof(t, fr(t));
        d.poll(t, &mut f);
    }
    assert_eq!(d.output_report(&[2, 0x81, 2]), Ok(Applied::Accel));
    assert_eq!(d.poll(50 + USB_SILENCE_MS, &mut f), Leds::Black);
    d.sof(500, fr(500));
    d.poll(500, &mut f);
    d.accel_sample(s(1));
    assert_eq!(d.accel_rate(), None);
    assert_eq!(d.input_report(), None);
}

#[test]
fn the_stream_does_not_change_frames_or_replies() {
    let mut quiet = Device::base(identity());
    let mut busy = base();
    assert_eq!(busy.output_report(&START_1000), Ok(Applied::Accel));
    let mut stream_reports = 0;
    for t in 1..800u32 {
        // The host goes quiet from 300 to 399 and then comes back.
        if !(300..400).contains(&t) {
            quiet.sof(t, fr(t));
            busy.sof(t, fr(t));
        }
        match t {
            100 => {
                for r in [
                    report(&[2, 0x2c, 0, 0xff, 1]),
                    report(&[2, 0x2d, 0, 0xff, 32, 128, 200]),
                    report(&[2, 0x2e, 0, 0xff, 60]),
                ] {
                    assert_eq!(quiet.output_report(&r), Ok(Applied::Lighting));
                    assert_eq!(busy.output_report(&r), Ok(Applied::Lighting));
                }
            }
            150 => {
                let r = report(&[2, 0x80, 4, 2, 10, 20, 30, 40, 50, 60]);
                assert_eq!(quiet.output_report(&r), Ok(Applied::Lighting));
                assert_eq!(busy.output_report(&r), Ok(Applied::Lighting));
            }
            200 => {
                quiet.set_orientation(Orientation::Horizontal);
                busy.set_orientation(Orientation::Horizontal);
            }
            500 => assert_eq!(busy.output_report(&START_1000), Ok(Applied::Accel)),
            _ => {}
        }
        if t % 3 == 0 {
            busy.accel_sample(s(t as i16));
        }
        let mut fq = [Rgb { r: 9, g: 9, b: 9 }; 22];
        let mut fb = fq;
        assert_eq!(quiet.poll(t, &mut fq), busy.poll(t, &mut fb), "at {t}");
        assert_eq!(fq, fb, "frame at {t}");
        for id in 0x2d..=0x36 {
            assert_eq!(quiet.feature(id), busy.feature(id), "GET {id:#x} at {t}");
        }
        // Every report the quiet one gives, the busy one gives too.
        if let Some(r) = quiet.input_report() {
            assert_eq!(busy.input_report(), Some(r), "at {t}");
        }
        // Stream reports come out of the busy one only.
        while let Some(r) = busy.input_report() {
            assert_eq!(r[..2], [1, 0x81], "at {t}");
            stream_reports += 1;
        }
    }
    assert!(stream_reports > 0, "the busy device streamed");
}
