//! Bus time (docs/per-led.md): milliseconds counted from the USB frame
//! number, with high bits a host sets.

use mh_core::{BusTime, BUS_TRUST_MS};

/// A bus time counting from frame 0 at local time 0, with a packet every
/// millisecond up to and including `until`.
fn counted(until: u32) -> BusTime {
    let mut b = BusTime::new();
    for t in 0..=until {
        b.sof(t, (t & 0x7ff) as u16);
    }
    b
}

#[test]
fn at_power_up_it_is_not_set_and_counts_from_the_first_frame_number_seen() {
    let mut b = BusTime::new();
    assert!(!b.is_set());
    assert_eq!(b.at_sof(), 0);
    b.sof(5000, 1234);
    assert_eq!(b.at_sof(), 1234);
    b.sof(5001, 1235);
    assert_eq!(b.at_sof(), 1235);
    assert!(!b.is_set());
}

#[test]
fn it_counts_on_when_the_frame_number_wraps() {
    let mut b = BusTime::new();
    b.sof(0, 2046);
    b.sof(1, 2047);
    b.sof(2, 0);
    b.sof(3, 1);
    assert_eq!(b.at_sof(), 2049);
}

#[test]
fn a_lost_packet_loses_no_time() {
    let mut b = BusTime::new();
    b.sof(0, 10);
    b.sof(2, 12);
    assert_eq!(b.at_sof(), 12);
    // The register is read, never counted: the same number twice adds nothing.
    b.sof(3, 12);
    assert_eq!(b.at_sof(), 12);
    b.sof(900, 909);
    assert_eq!(b.at_sof(), 909);
}

#[test]
fn only_the_low_11_bits_of_a_frame_number_are_read() {
    let mut b = BusTime::new();
    b.sof(0, 0xf805);
    assert_eq!(b.at_sof(), 5);
}

#[test]
fn a_set_keeps_the_frame_number_and_takes_the_nearest_high_bits() {
    let base = 2441 * 2048; // 4_999_168
    let set = |frame: u16, estimate: u32| {
        let mut b = BusTime::new();
        b.sof(0, frame);
        b.set(estimate);
        assert!(b.is_set());
        assert_eq!(b.at_sof() & 0x7ff, u32::from(frame));
        b.at_sof()
    };
    // The estimate is 732 ms ahead of the frame number: same 2048.
    assert_eq!(set(100, base + 832), base + 100);
    // The frame number has wrapped since the estimate was made.
    assert_eq!(set(10, base + 2000), base + 2048 + 10);
    // The estimate is ahead of a frame number that has not wrapped yet.
    assert_eq!(set(2000, base + 10), base - 48);
    // Exactly 1024 away is not more than 1024: nothing is added or taken.
    assert_eq!(set(1024, base), base + 1024);
    assert_eq!(set(0, base + 1024), base);
    assert_eq!(set(1025, base), base - 1023);
    assert_eq!(set(0, base + 1025), base + 2048);
    // Round the ends of the 32 bits.
    assert_eq!(set(2040, 5), u32::MAX - 7);
    assert_eq!(set(3, u32::MAX - 1), 3);
}

#[test]
fn once_set_it_counts_on_from_there() {
    let mut b = counted(50);
    b.set(1_000_000);
    let at = b.at_sof();
    assert_eq!(at & 0x7ff, 50);
    b.sof(51, 51);
    b.sof(52, 52);
    assert_eq!(b.at_sof(), at + 2);
    assert!(b.is_set());
}

#[test]
fn a_bus_reset_leaves_it_counting_and_not_set() {
    let mut b = counted(50);
    b.set(1_000_000);
    let at = b.at_sof();
    b.reset();
    assert!(!b.is_set());
    assert_eq!(b.at_sof(), at);
    b.sof(51, 51);
    assert_eq!(b.at_sof(), at + 1);
    assert!(!b.is_set());
}

#[test]
fn a_second_without_a_packet_by_the_units_own_timer_and_it_is_not_set() {
    assert_eq!(BUS_TRUST_MS, 1000);
    let mut b = counted(50);
    b.set(1_000_000);
    b.expire(1049);
    assert!(b.is_set());
    b.expire(1050);
    assert!(!b.is_set());

    // The next packet says so too, when nothing looked in between.
    let mut b = counted(50);
    b.set(1_000_000);
    let at = b.at_sof();
    b.sof(1049, 1049);
    assert!(b.is_set());
    b.sof(2049, 1);
    assert!(!b.is_set());
    // It went on counting from the frame number.
    assert_eq!(b.at_sof(), at + 999 + 1000);
}

#[test]
fn a_packet_brings_no_trust_back() {
    let mut b = counted(50);
    b.set(1_000_000);
    b.expire(5000);
    b.sof(5001, 9);
    b.expire(5002);
    assert!(!b.is_set());
}

#[test]
fn between_packets_the_units_own_timer_carries_it() {
    let mut b = BusTime::new();
    assert_eq!(b.now(77), 0);
    b.sof(100, 50);
    assert_eq!(b.now(100), 50);
    assert_eq!(b.now(103), 53);
    b.sof(104, 54);
    assert_eq!(b.now(104), 54);
    // A clock read a moment before the packet came in is not ahead of it.
    assert_eq!(b.now(103), 54);
    // The count at the last packet stays what the frame number said.
    assert_eq!(b.at_sof(), 54);
}

#[test]
fn nothing_makes_it_panic() {
    let ends = [0, 1, 999, 1000, 0x7fff_ffff, 0x8000_0000, u32::MAX];
    for a in ends {
        for c in ends {
            let mut b = BusTime::new();
            b.expire(a);
            let _ = b.now(a);
            b.set(c);
            b.sof(a, c as u16);
            b.expire(c);
            b.sof(c, a as u16);
            b.set(a);
            let _ = (b.now(c), b.now(a), b.at_sof(), b.is_set());
            b.reset();
        }
    }
}
