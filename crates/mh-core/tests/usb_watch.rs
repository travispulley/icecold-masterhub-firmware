use mh_core::{Link, UsbWatch, USB_SILENCE_MS};

#[test]
fn silence_limit_is_100_ms() {
    assert_eq!(USB_SILENCE_MS, 100);
}

#[test]
fn down_before_any_packet() {
    assert_eq!(UsbWatch::new().link(0), Link::Down);
}

#[test]
fn default_is_new() {
    assert_eq!(UsbWatch::default().link(5), Link::Down);
}

#[test]
fn up_for_99_ms_after_a_packet_and_down_at_100() {
    let mut w = UsbWatch::new();
    w.sof(10);
    assert_eq!(w.link(10), Link::Up);
    assert_eq!(w.link(109), Link::Up);
    assert_eq!(w.link(110), Link::Down);
}

#[test]
fn a_new_packet_brings_it_back() {
    let mut w = UsbWatch::new();
    w.sof(10);
    assert_eq!(w.link(200), Link::Down);
    w.sof(500);
    assert_eq!(w.link(500), Link::Up);
}

#[test]
fn the_clock_may_wrap_between_packet_and_check() {
    let mut w = UsbWatch::new();
    w.sof(u32::MAX - 10);
    assert_eq!(w.link(88), Link::Up); // 99 ms later
    assert_eq!(w.link(89), Link::Down); // 100 ms later
}

#[test]
fn down_stays_down_when_the_clock_comes_round_again() {
    let mut w = UsbWatch::new();
    w.sof(1000);
    assert_eq!(w.link(1100), Link::Down);
    assert_eq!(w.link(1000), Link::Down); // 49 days on, same clock value
    assert_eq!(w.link(1050), Link::Down);
}

#[test]
fn a_packet_stamped_just_after_the_check_counts_as_fresh() {
    let mut w = UsbWatch::new();
    w.sof(1001);
    assert_eq!(w.link(1000), Link::Up);
    assert_eq!(w.link(1100), Link::Up); // 99 ms
    assert_eq!(w.link(1101), Link::Down); // 100 ms
}

#[test]
fn a_packet_stamped_just_after_the_check_counts_across_the_wrap() {
    let mut w = UsbWatch::new();
    w.sof(2);
    assert_eq!(w.link(u32::MAX), Link::Up);
}

#[test]
fn a_packet_while_up_extends_the_window() {
    let mut w = UsbWatch::new();
    w.sof(0);
    w.sof(90);
    assert_eq!(w.link(150), Link::Up);
    assert_eq!(w.link(189), Link::Up);
    assert_eq!(w.link(190), Link::Down);
}

#[test]
fn down_stays_down_when_the_clock_comes_round_across_the_wrap() {
    let mut w = UsbWatch::new();
    w.sof(u32::MAX - 10);
    assert_eq!(w.link(89), Link::Down);
    assert_eq!(w.link(u32::MAX - 10), Link::Down);
    assert_eq!(w.link(u32::MAX - 5), Link::Down);
}

#[test]
fn a_stamp_handed_in_again_after_down_is_ignored() {
    let mut w = UsbWatch::new();
    w.sof(1000);
    assert_eq!(w.link(1100), Link::Down);
    w.sof(1000);
    assert_eq!(w.link(1100), Link::Down);
    assert_eq!(w.link(1000u32.wrapping_add(0x8000_0000)), Link::Down);
    w.sof(1001);
    assert_eq!(w.link(1001), Link::Up);
}

#[test]
fn re_feeding_one_stamp_never_lights_up_again() {
    // A main loop that calls `sof` with the last stamp it saw on every pass.
    let mut w = UsbWatch::new();
    w.sof(5000);
    let mut t = 5000u32;
    let mut run = 0u64; // how far the clock has gone, unwrapped
    let mut down_at = None;
    while run < 1 << 32 {
        w.sof(5000);
        let link = w.link(t);
        match down_at {
            Some(at) => assert_eq!(link, Link::Down, "at {t}, Down since {at}"),
            None if link == Link::Down => down_at = Some(t),
            None => {}
        }
        // 50 ms steps through the first silence, then round the clock.
        let step = if run < 300 { 50 } else { 1_000_003 };
        t = t.wrapping_add(step);
        run += u64::from(step);
    }
    assert_eq!(down_at, Some(5100));
}

#[test]
fn the_same_stamp_while_up_changes_nothing() {
    let mut w = UsbWatch::new();
    w.sof(10);
    w.sof(10);
    assert_eq!(w.link(109), Link::Up);
    assert_eq!(w.link(110), Link::Down);
}

#[test]
fn an_age_of_half_the_clock_is_a_stamp_ahead() {
    // 2^31 - 1 ms old is still old ...
    let mut w = UsbWatch::new();
    w.sof(0);
    assert_eq!(w.link(0x7fff_ffff), Link::Down);
    // ... and 2^31 ms reads as a packet stamped ahead of the check.
    let mut w = UsbWatch::new();
    w.sof(0);
    assert_eq!(w.link(0x8000_0000), Link::Up);
}
