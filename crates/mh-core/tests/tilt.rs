use mh_core::{decode_sample, Orientation, Tilt, TiltConfig};

const WIDE: [i16; 3] = [200, 10, 990]; // leaning back, horizontal
const TALL: [i16; 3] = [10, -200, 990]; // leaning back, vertical
const FLAT: [i16; 3] = [5, -5, 1024]; // lying on a table

fn tilt() -> Tilt {
    Tilt::new(TiltConfig::DEFAULT)
}

/// A tilt that has settled Horizontal, with the clock at 200.
fn settled_horizontal() -> Tilt {
    let mut t = tilt();
    t.sample(0, WIDE);
    assert_eq!(t.sample(200, WIDE), Some(Orientation::Horizontal));
    t
}

/// Feeds `xyz` every 10 ms from `from` to `to` inclusive and says whether
/// anything was ever returned.
fn feed(t: &mut Tilt, from: u32, to: u32, xyz: [i16; 3]) -> Option<Orientation> {
    let mut out = None;
    let mut now = from;
    while now <= to {
        if let Some(o) = t.sample(now, xyz) {
            out = Some(o);
        }
        now += 10;
    }
    out
}

#[test]
fn defaults_are_the_documented_ones() {
    let c = TiltConfig::DEFAULT;
    assert_eq!(c.offset, [0, 0, 0]);
    assert_eq!(c.horizontal_axis, 0);
    assert_eq!(c.vertical_axis, 1);
    assert_eq!(c.enter, 64);
    assert_eq!(c.dominance, 2);
    assert_eq!(c.settle_ms, 200);
}

#[test]
fn nothing_is_settled_at_first() {
    assert_eq!(tilt().orientation(), None);
}

#[test]
fn a_reading_settles_after_200_ms() {
    let mut t = tilt();
    assert_eq!(t.sample(0, WIDE), None);
    assert_eq!(t.sample(199, WIDE), None);
    assert_eq!(t.sample(200, WIDE), Some(Orientation::Horizontal));
    assert_eq!(t.sample(201, WIDE), None); // reported once
    assert_eq!(t.orientation(), Some(Orientation::Horizontal));
}

#[test]
fn it_changes_over_after_another_200_ms() {
    let mut t = settled_horizontal();
    assert_eq!(t.sample(1000, TALL), None);
    assert_eq!(t.sample(1199, TALL), None);
    assert_eq!(t.orientation(), Some(Orientation::Horizontal));
    assert_eq!(t.sample(1200, TALL), Some(Orientation::Vertical));
    assert_eq!(t.orientation(), Some(Orientation::Vertical));
    assert_eq!(t.sample(1300, TALL), None);
}

#[test]
fn lying_flat_changes_nothing() {
    let mut t = settled_horizontal();
    assert_eq!(feed(&mut t, 300, 10_300, FLAT), None);
    assert_eq!(t.orientation(), Some(Orientation::Horizontal));

    let mut t = tilt();
    assert_eq!(feed(&mut t, 0, 10_000, FLAT), None);
    assert_eq!(t.orientation(), None);
}

#[test]
fn the_threshold_is_inclusive() {
    let mut t = tilt();
    assert_eq!(
        feed(&mut t, 0, 300, [64, 0, 1000]),
        Some(Orientation::Horizontal)
    );

    let mut t = tilt();
    assert_eq!(feed(&mut t, 0, 1000, [63, 0, 1000]), None);
    assert_eq!(t.orientation(), None);

    let mut t = tilt();
    assert_eq!(
        feed(&mut t, 0, 300, [0, -64, 1000]),
        Some(Orientation::Vertical)
    );

    let mut t = tilt();
    assert_eq!(feed(&mut t, 0, 1000, [0, -63, 1000]), None);
}

#[test]
fn the_deciding_axis_must_dominate() {
    let mut t = tilt();
    assert_eq!(
        feed(&mut t, 0, 300, [200, 100, 900]),
        Some(Orientation::Horizontal)
    );

    let mut t = tilt();
    assert_eq!(feed(&mut t, 0, 1000, [200, 101, 900]), None);

    let mut t = tilt();
    assert_eq!(feed(&mut t, 0, 1000, [150, 150, 900]), None);

    // and the same the other way round
    let mut t = tilt();
    assert_eq!(
        feed(&mut t, 0, 300, [100, 200, 900]),
        Some(Orientation::Vertical)
    );
    let mut t = tilt();
    assert_eq!(feed(&mut t, 0, 1000, [101, 200, 900]), None);
}

#[test]
fn a_gap_restarts_the_wait() {
    let mut t = settled_horizontal();
    assert_eq!(t.sample(0, TALL), None);
    assert_eq!(t.sample(100, FLAT), None);
    assert_eq!(t.sample(150, TALL), None);
    assert_eq!(t.sample(349, TALL), None);
    assert_eq!(t.sample(350, TALL), Some(Orientation::Vertical));
}

#[test]
fn a_reading_equal_to_the_settled_one_clears_the_pending_one() {
    let mut t = settled_horizontal();
    assert_eq!(t.sample(1000, TALL), None);
    assert_eq!(t.sample(1100, WIDE), None);
    assert_eq!(t.sample(1150, TALL), None);
    assert_eq!(t.sample(1349, TALL), None);
    assert_eq!(t.sample(1350, TALL), Some(Orientation::Vertical));
}

#[test]
fn the_sign_does_not_matter() {
    let mut t = tilt();
    assert_eq!(
        feed(&mut t, 0, 300, [-200, 10, 990]),
        Some(Orientation::Horizontal)
    );
    let mut t = tilt();
    assert_eq!(
        feed(&mut t, 0, 300, [10, 200, 990]),
        Some(Orientation::Vertical)
    );
}

#[test]
fn the_offset_comes_off_first() {
    let config = TiltConfig {
        offset: [100, 0, 0],
        ..TiltConfig::DEFAULT
    };
    let mut t = Tilt::new(config);
    assert_eq!(
        feed(&mut t, 0, 300, [164, 0, 1000]),
        Some(Orientation::Horizontal)
    );
    let mut t = Tilt::new(config);
    assert_eq!(feed(&mut t, 0, 1000, [163, 0, 1000]), None);
}

#[test]
fn all_zero_samples_are_ignored() {
    let mut t = settled_horizontal();
    assert_eq!(feed(&mut t, 300, 10_300, [0, 0, 0]), None);
    assert_eq!(t.orientation(), Some(Orientation::Horizontal));

    // zeros between two TALL samples do not restart the wait
    let mut t = settled_horizontal();
    assert_eq!(t.sample(1000, TALL), None);
    assert_eq!(t.sample(1100, [0, 0, 0]), None);
    assert_eq!(t.sample(1200, TALL), Some(Orientation::Vertical));
}

#[test]
fn the_extremes_do_not_panic() {
    let mut t = tilt();
    assert_eq!(feed(&mut t, 0, 1000, [i16::MIN; 3]), None);
    assert_eq!(feed(&mut t, 1000, 2000, [i16::MAX; 3]), None);
    assert_eq!(t.orientation(), None);

    let mut t = tilt();
    assert_eq!(
        feed(&mut t, 0, 300, [i16::MIN, 0, 0]),
        Some(Orientation::Horizontal)
    );

    // the offset at its most negative: a sample is 0 or 65535 counts off
    let config = TiltConfig {
        offset: [i16::MIN; 3],
        ..TiltConfig::DEFAULT
    };
    let mut t = Tilt::new(config);
    assert_eq!(feed(&mut t, 0, 1000, [i16::MAX; 3]), None); // both axes equal
    assert_eq!(feed(&mut t, 1000, 2000, [i16::MIN; 3]), None); // both 0
    assert_eq!(feed(&mut t, 2000, 3000, [0, 0, 1]), None); // both 32768
    assert_eq!(t.orientation(), None);

    // the threshold at its highest is inclusive too
    let config = TiltConfig {
        enter: i16::MAX,
        ..TiltConfig::DEFAULT
    };
    let mut t = Tilt::new(config);
    assert_eq!(
        feed(&mut t, 0, 300, [i16::MAX, 1, 0]),
        Some(Orientation::Horizontal)
    );
    let mut t = Tilt::new(config);
    assert_eq!(feed(&mut t, 0, 1000, [i16::MAX - 1, 1, 0]), None);

    // the largest dominance does not overflow: 255 x 32767 beats 32768, so
    // [MIN, MAX, 0] reads nothing, and [MAX, 1, 0] still reads Horizontal
    let config = TiltConfig {
        enter: i16::MAX,
        dominance: u8::MAX,
        ..TiltConfig::DEFAULT
    };
    let mut t = Tilt::new(config);
    assert_eq!(feed(&mut t, 0, 1000, [i16::MIN, i16::MAX, 0]), None);
    assert_eq!(t.orientation(), None);
    assert_eq!(
        feed(&mut t, 1000, 2000, [i16::MAX, 1, 0]),
        Some(Orientation::Horizontal)
    );
}

#[test]
fn a_pending_reading_replaced_by_the_other_one_restarts_the_wait() {
    // before anything has settled
    let mut t = tilt();
    assert_eq!(t.sample(0, WIDE), None);
    assert_eq!(t.sample(100, TALL), None);
    assert_eq!(t.sample(299, TALL), None);
    assert_eq!(t.sample(300, TALL), Some(Orientation::Vertical));

    let mut t = tilt();
    assert_eq!(t.sample(0, TALL), None);
    assert_eq!(t.sample(100, WIDE), None);
    assert_eq!(t.sample(299, WIDE), None);
    assert_eq!(t.sample(300, WIDE), Some(Orientation::Horizontal));
}

#[test]
fn the_clock_may_wrap_during_the_wait() {
    let mut t = tilt();
    assert_eq!(t.sample(u32::MAX - 50, WIDE), None);
    assert_eq!(t.sample(148, WIDE), None); // 199 ms later
    assert_eq!(t.sample(149, WIDE), Some(Orientation::Horizontal)); // 200 ms
}

#[test]
fn the_axes_are_settings() {
    let swapped = TiltConfig {
        horizontal_axis: 1,
        vertical_axis: 0,
        ..TiltConfig::DEFAULT
    };
    let mut t = Tilt::new(swapped);
    assert_eq!(feed(&mut t, 0, 300, WIDE), Some(Orientation::Vertical));

    // an axis of 7 behaves as 2: Z carries gravity when the Base is flat
    let z = TiltConfig {
        horizontal_axis: 7,
        vertical_axis: 0,
        ..TiltConfig::DEFAULT
    };
    let mut t = Tilt::new(z);
    assert_eq!(feed(&mut t, 0, 300, FLAT), Some(Orientation::Horizontal));
    let mut t = Tilt::new(z);
    assert_eq!(feed(&mut t, 0, 300, [0, 990, 10]), None); // not read as Y
    let mut t = Tilt::new(z);
    assert_eq!(
        feed(&mut t, 0, 300, [990, 0, 10]),
        Some(Orientation::Vertical)
    );
    let two = TiltConfig {
        horizontal_axis: 2,
        ..z
    };
    let mut t = Tilt::new(two);
    assert_eq!(feed(&mut t, 0, 300, FLAT), Some(Orientation::Horizontal));
}

#[test]
fn zero_settle_time_reports_on_the_first_sample() {
    let config = TiltConfig {
        settle_ms: 0,
        ..TiltConfig::DEFAULT
    };
    let mut t = Tilt::new(config);
    assert_eq!(t.sample(5, WIDE), Some(Orientation::Horizontal));
    assert_eq!(t.sample(6, WIDE), None);
    assert_eq!(t.sample(7, TALL), Some(Orientation::Vertical));
    assert_eq!(t.orientation(), Some(Orientation::Vertical));
}

#[test]
fn the_wire_bytes_are_1_and_0() {
    assert_eq!(Orientation::Horizontal.wire(), 1);
    assert_eq!(Orientation::Vertical.wire(), 0);
}

// The sensor's six data bytes are X, Y, Z, each low byte first; an axis is
// the high byte times 16 plus the top four bits of the low byte.

#[test]
fn decoding_zero_bytes_gives_zeros() {
    assert_eq!(decode_sample([0; 6]), [0, 0, 0]);
}

#[test]
fn decoding_one_g_gives_1024() {
    assert_eq!(decode_sample([0x00, 0x40, 0, 0, 0, 0]), [1024, 0, 0]);
}

#[test]
fn decoding_the_ends_of_the_range_and_minus_one() {
    assert_eq!(decode_sample([0xf0, 0x7f, 0, 0, 0, 0]), [2047, 0, 0]);
    assert_eq!(decode_sample([0x00, 0x80, 0, 0, 0, 0]), [-2048, 0, 0]);
    assert_eq!(decode_sample([0xf0, 0xff, 0, 0, 0, 0]), [-1, 0, 0]);
}

#[test]
fn the_low_bytes_bottom_four_bits_change_nothing() {
    // the new-data bit (bit 0) included
    assert_eq!(decode_sample([1, 0, 1, 0, 1, 0]), [0, 0, 0]);
    for bits in 0..16u8 {
        assert_eq!(
            decode_sample([bits, 0x40, 0xf0 | bits, 0xff, bits, 0x80]),
            [1024, -1, -2048],
            "bits {bits:x}"
        );
    }
}

#[test]
fn decoding_puts_the_axes_in_x_y_z_order() {
    assert_eq!(decode_sample([0x10, 0, 0x20, 0, 0x30, 0]), [1, 2, 3]);
    assert_eq!(
        decode_sample([0x00, 0x40, 0x00, 0xc0, 0xf0, 0x7f]),
        [1024, -1024, 2047]
    );
}
