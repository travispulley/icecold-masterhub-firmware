use mh_core::{
    Applied, Identity, Lead, Quadrature, RollerDevice, Rollers, ROLL_BACKLOG, ROLL_STALE_MS,
};
use mh_protocol::{get_reply, Ignored, Image, State, Unit, FEATURE_LEN, REPORT_LEN, VERSION};

const SERIAL: &[u8] = b"TESTSERIAL0000000002";
const CONFIG: [u8; 4] = [1, 2, 3, 4];

/// The A-leading cycle, starting after `(false, false)`.
const CW: [(bool, bool); 4] = [(true, false), (true, true), (false, true), (false, false)];
/// The B-leading cycle, starting after `(false, false)`.
const CCW: [(bool, bool); 4] = [(false, true), (true, true), (true, false), (false, false)];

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
fn out(head: &[u8]) -> [u8; REPORT_LEN] {
    let mut r = [0u8; REPORT_LEN];
    r[..head.len()].copy_from_slice(head);
    r
}

/// Feeds the pin states to a decoder and collects the answers.
fn run(q: &mut Quadrature, states: &[(bool, bool)]) -> Vec<Option<Lead>> {
    states.iter().map(|&(a, b)| q.update(a, b)).collect()
}

/// Where one roller's pins are, so that each call turns it one half cycle
/// further, A or B leading, from wherever the pins stand (both low or both
/// high).
struct Spin {
    roller: usize,
    high: bool,
}

impl Spin {
    /// A roller with both pins low, looked at once.
    fn new(roller: usize, mut pins: impl FnMut(usize, bool, bool)) -> Spin {
        pins(roller, false, false);
        Spin {
            roller,
            high: false,
        }
    }

    fn half(&mut self, lead_a: bool, mut pins: impl FnMut(usize, bool, bool)) {
        let seq = match (self.high, lead_a) {
            (false, true) => [(true, false), (true, true)],
            (false, false) => [(false, true), (true, true)],
            (true, true) => [(false, true), (false, false)],
            (true, false) => [(true, false), (false, false)],
        };
        for (a, b) in seq {
            pins(self.roller, a, b);
        }
        self.high = !self.high;
    }
}

fn reports(rollers: &mut Rollers) -> Vec<[u8; REPORT_LEN]> {
    let mut v = Vec::new();
    while let Some(r) = rollers.report() {
        v.push(r);
        assert!(v.len() < 1000);
    }
    v
}

// ---------------------------------------------------------------- Quadrature

#[test]
fn a_full_a_leading_cycle_is_two_half_cycles() {
    let mut q = Quadrature::new();
    assert_eq!(q.update(false, false), None);
    assert_eq!(run(&mut q, &CW), [None, Some(Lead::A), None, Some(Lead::A)]);
}

#[test]
fn a_full_b_leading_cycle_is_two_half_cycles() {
    let mut q = Quadrature::new();
    assert_eq!(q.update(false, false), None);
    assert_eq!(
        run(&mut q, &CCW),
        [None, Some(Lead::B), None, Some(Lead::B)]
    );
}

#[test]
fn the_first_look_counts_nothing() {
    for (a, b) in [(false, false), (true, false), (true, true), (false, true)] {
        assert_eq!(Quadrature::new().update(a, b), None);
        assert_eq!(Quadrature::default().update(a, b), None);
    }
}

#[test]
fn unchanged_pins_count_nothing() {
    // After any state reached along the A-leading cycle, repeats count
    // nothing and the rest of the half cycle still counts once.
    for stop in 0..4 {
        let mut q = Quadrature::new();
        q.update(false, false);
        let mut results = run(&mut q, &CW[..stop]);
        let (a, b) = if stop == 0 {
            (false, false)
        } else {
            CW[stop - 1]
        };
        for _ in 0..100 {
            results.push(q.update(a, b));
        }
        // Stopping at 11 already counted; the rest of the cycle then counts
        // once more at 00. Stopping before it, the half cycle counts at 11.
        let counted = results.iter().filter(|r| r.is_some()).count();
        let after = run(&mut q, &CW[stop..]);
        let counted_after = after.iter().filter(|r| r.is_some()).count();
        assert_eq!(counted + counted_after, 2, "stop {stop}");
        assert!(results[stop..].iter().all(|r| r.is_none()));
    }
}

#[test]
fn out_and_back_counts_nothing() {
    let mut q = Quadrature::new();
    q.update(false, false);
    assert_eq!(run(&mut q, &[(true, false), (false, false)]), [None, None]);
    assert_eq!(run(&mut q, &CW[..2]), [None, Some(Lead::A)]);
}

#[test]
fn a_chattering_pin_counts_nothing() {
    let mut q = Quadrature::new();
    q.update(false, false);
    for _ in 0..50 {
        assert_eq!(q.update(true, false), None);
        assert_eq!(q.update(false, false), None);
    }
    let mut q = Quadrature::new();
    q.update(false, false);
    for _ in 0..50 {
        assert_eq!(q.update(false, true), None);
        assert_eq!(q.update(false, false), None);
    }
}

#[test]
fn a_start_between_equal_states_counts_nothing_until_one_is_reached() {
    let mut q = Quadrature::new();
    assert_eq!(q.update(true, false), None);
    assert_eq!(q.update(true, true), None);
    assert_eq!(
        run(&mut q, &[(false, true), (false, false)]),
        [None, Some(Lead::A)]
    );
}

#[test]
fn a_missed_edge_counts_nothing_and_the_next_half_cycle_counts() {
    let mut q = Quadrature::new();
    q.update(false, false);
    assert_eq!(q.update(true, true), None);
    assert_eq!(
        run(&mut q, &[(false, true), (false, false)]),
        [None, Some(Lead::A)]
    );

    let mut q = Quadrature::new();
    q.update(false, false);
    assert_eq!(q.update(true, false), None);
    assert_eq!(q.update(false, true), None); // both changed
    assert_eq!(q.update(false, false), None); // the count restarted
    assert_eq!(run(&mut q, &CW[..2]), [None, Some(Lead::A)]);

    // Both pins changing at once is not a step, even when the count before
    // it and the single step after it would add up to a half cycle.
    let mut q = Quadrature::new();
    assert_eq!(
        run(&mut q, &[(true, false), (false, true), (false, false)]),
        [None, None, None]
    );

    let mut q = Quadrature::new();
    assert_eq!(
        run(
            &mut q,
            &[
                (false, false),
                (true, false),
                (false, true),
                (true, false),
                (false, false)
            ]
        ),
        [None, None, None, None, None]
    );
}

#[test]
fn reversing_in_mid_cycle_gives_one_step_each_way_at_most() {
    let mut q = Quadrature::new();
    q.update(false, false);
    assert_eq!(run(&mut q, &CW[..2]), [None, Some(Lead::A)]);
    assert_eq!(
        run(&mut q, &[(true, false), (false, false)]),
        [None, Some(Lead::B)]
    );
}

/// A model of the decoder written from its rule, not from its code: a
/// position in quarter steps along the cycle 00, 10, 11, 01 (as `ab`) and the
/// position at which the pins were last equal.
struct Model {
    last: Option<usize>,
    position: i32,
    /// The position of the last equal state, or none while it is not known.
    anchor: Option<i32>,
}

impl Model {
    /// The cycle, in the order the pins go through it when A leads.
    const CYCLE: [(bool, bool); 4] = [(false, false), (true, false), (true, true), (false, true)];

    fn new() -> Model {
        Model {
            last: None,
            position: 0,
            anchor: None,
        }
    }

    fn equal(place: usize) -> bool {
        place == 0 || place == 2
    }

    fn update(&mut self, a: bool, b: bool) -> Option<Lead> {
        let place = Model::CYCLE.iter().position(|&s| s == (a, b)).unwrap();
        let Some(last) = self.last else {
            self.last = Some(place);
            if Model::equal(place) {
                self.anchor = Some(self.position);
            }
            return None;
        };
        self.last = Some(place);
        match (place + 4 - last) % 4 {
            0 => None,
            2 => {
                // Both pins changed: an edge was missed.
                self.anchor = Model::equal(place).then_some(self.position);
                None
            }
            turn => {
                self.position += if turn == 1 { 1 } else { -1 };
                if !Model::equal(place) {
                    return None;
                }
                let lead = match self.anchor.map(|anchor| self.position - anchor) {
                    Some(2) => Some(Lead::A),
                    Some(-2) => Some(Lead::B),
                    _ => None,
                };
                self.anchor = Some(self.position);
                lead
            }
        }
    }
}

#[test]
fn every_sequence_of_pin_states_agrees_with_a_position_model() {
    const STATES: [(bool, bool); 4] = [(false, false), (true, false), (true, true), (false, true)];
    for n in 0..(1u32 << 18) {
        let mut q = Quadrature::new();
        let mut model = Model::new();
        for i in 0..9 {
            let (a, b) = STATES[((n >> (2 * i)) & 3) as usize];
            assert_eq!(
                q.update(a, b),
                model.update(a, b),
                "sequence {n:#x}, look {i}"
            );
        }
    }
}

// ------------------------------------------------------------------- Rollers

#[test]
fn a_new_pair_has_nothing_to_report() {
    assert_eq!(Rollers::new().report(), None);
    assert_eq!(Rollers::default().report(), None);
}

#[test]
fn roller_0_reads_a_leading_as_down() {
    let mut r = Rollers::new();
    r.pins(0, false, false);
    r.pins(0, CW[0].0, CW[0].1);
    r.pins(0, CW[1].0, CW[1].1);
    let report = r.report().expect("a report");
    assert_eq!(report[6..8], [0x01, 0xff]);
    assert_eq!(r.report(), None);
}

#[test]
fn roller_0_reads_b_leading_as_up() {
    let mut r = Rollers::new();
    r.pins(0, false, false);
    r.pins(0, CCW[0].0, CCW[0].1);
    r.pins(0, CCW[1].0, CCW[1].1);
    let report = r.report().expect("a report");
    assert_eq!(report[6..8], [0x00, 0xff]);
    assert_eq!(r.report(), None);
}

#[test]
fn roller_1_is_the_other_way_round() {
    let mut r = Rollers::new();
    r.pins(1, false, false);
    for &(a, b) in &CW[..2] {
        r.pins(1, a, b);
    }
    assert_eq!(r.report().expect("a report")[6..8], [0xff, 0x00]);
    assert_eq!(r.report(), None);

    let mut r = Rollers::new();
    r.pins(1, false, false);
    for &(a, b) in &CCW[..2] {
        r.pins(1, a, b);
    }
    assert_eq!(r.report().expect("a report")[6..8], [0xff, 0x01]);
    assert_eq!(r.report(), None);
}

#[test]
fn one_report_can_carry_both_rollers() {
    let mut r = Rollers::new();
    r.pins(0, false, false);
    r.pins(1, false, false);
    for &(a, b) in &CW[..2] {
        r.pins(0, a, b);
        r.pins(1, a, b);
    }
    assert_eq!(r.report().expect("a report")[6..8], [0x01, 0x00]);
    assert_eq!(r.report(), None);
}

#[test]
fn the_report_is_the_vendors_turn_report() {
    let mut r = Rollers::new();
    r.pins(0, false, false);
    r.pins(0, true, false);
    r.pins(0, true, true);
    let report = r.report().expect("a report");
    assert_eq!(report[..6], [0x01, 0x2a, 0x04, 0x00, 0x01, 0x02]);
    assert!(report[8..].iter().all(|&b| b == 0));
}

#[test]
fn steps_wait_and_come_out_one_per_report() {
    let mut r = Rollers::new();
    let mut s = Spin::new(0, |n, a, b| r.pins(n, a, b));
    for _ in 0..5 {
        s.half(true, |n, a, b| r.pins(n, a, b));
    }
    let v = reports(&mut r);
    assert_eq!(v.len(), 5);
    assert!(v.iter().all(|x| x[6] == 0x01 && x[7] == 0xff));
}

#[test]
fn opposite_steps_cancel() {
    let mut r = Rollers::new();
    let mut s = Spin::new(0, |n, a, b| r.pins(n, a, b));
    for _ in 0..3 {
        s.half(true, |n, a, b| r.pins(n, a, b));
    }
    for _ in 0..2 {
        s.half(false, |n, a, b| r.pins(n, a, b));
    }
    let v = reports(&mut r);
    assert_eq!(v.len(), 1);
    assert_eq!(v[0][6], 0x01);

    let mut r = Rollers::new();
    let mut s = Spin::new(0, |n, a, b| r.pins(n, a, b));
    for _ in 0..3 {
        s.half(true, |n, a, b| r.pins(n, a, b));
    }
    for _ in 0..3 {
        s.half(false, |n, a, b| r.pins(n, a, b));
    }
    assert_eq!(r.report(), None);
}

#[test]
fn no_more_than_the_backlog_waits() {
    assert_eq!(ROLL_BACKLOG, 32);

    let mut r = Rollers::new();
    let mut s = Spin::new(0, |n, a, b| r.pins(n, a, b));
    for _ in 0..100 {
        s.half(true, |n, a, b| r.pins(n, a, b));
    }
    let v = reports(&mut r);
    assert_eq!(v.len(), 32);
    assert!(v.iter().all(|x| x[6] == 0x01));

    // Roller 1 with A leading is Up.
    let mut r = Rollers::new();
    let mut s = Spin::new(1, |n, a, b| r.pins(n, a, b));
    for _ in 0..100 {
        s.half(true, |n, a, b| r.pins(n, a, b));
    }
    let v = reports(&mut r);
    assert_eq!(v.len(), 32);
    assert!(v.iter().all(|x| x[7] == 0x00));
}

#[test]
fn past_the_backlog_a_step_the_other_way_still_counts() {
    let mut r = Rollers::new();
    let mut s = Spin::new(0, |n, a, b| r.pins(n, a, b));
    for _ in 0..100 {
        s.half(true, |n, a, b| r.pins(n, a, b));
    }
    for _ in 0..2 {
        s.half(false, |n, a, b| r.pins(n, a, b));
    }
    assert_eq!(reports(&mut r).len(), 30);
}

#[test]
fn clear_drops_waiting_steps_and_keeps_the_pins() {
    let mut r = Rollers::new();
    let mut s = Spin::new(0, |n, a, b| r.pins(n, a, b));
    for _ in 0..3 {
        s.half(true, |n, a, b| r.pins(n, a, b));
    }
    r.clear();
    assert_eq!(r.report(), None);
    s.half(true, |n, a, b| r.pins(n, a, b));
    assert_eq!(reports(&mut r).len(), 1);
}

#[test]
fn a_roller_that_does_not_exist_is_ignored() {
    let mut r = Rollers::new();
    for n in [2, usize::MAX] {
        r.pins(n, false, false);
        for &(a, b) in CW.iter().chain(CCW.iter()) {
            r.pins(n, a, b);
        }
    }
    assert_eq!(r.report(), None);
}

// -------------------------------------------------------------- RollerDevice

/// The host sends a packet and the device is polled, each millisecond for 5
/// successive milliseconds from `*now`; the link is Up afterwards.
fn up(d: &mut RollerDevice, now: &mut u32) {
    for _ in 0..5 {
        *now += 1;
        d.sof(*now);
        d.poll(*now);
    }
}

#[test]
fn it_refuses_the_service_commands_and_ignores_the_rest() {
    let mut d = RollerDevice::new(identity());
    assert_eq!(
        d.output_report(&out(&[0x02, 0x2a])),
        Ok(Applied::Refused(0x2a))
    );
    assert_eq!(
        d.output_report(&out(&[0x02, 0x2c, 0x02, 0xff, 1])),
        Err(Ignored::Unknown(0x2c))
    );
    assert_eq!(
        d.output_report(&out(&[0x02, 0x80, 0, 1, 9, 9, 9])),
        Err(Ignored::Unknown(0x80))
    );
    assert_eq!(d.output_report(&[]), Err(Ignored::TooShort));
    for cmd in 0..=255u8 {
        let _ = d.output_report(&out(&[0x02, cmd]));
    }
}

#[test]
fn its_gets_carry_the_identity() {
    let d = RollerDevice::new(identity());

    let f = d.feature(0x30);
    assert_eq!(f[0], 0x30);
    assert_eq!(f[1] as usize, SERIAL.len());
    assert_eq!(&f[2..2 + SERIAL.len()], SERIAL);

    let mut want = [0u8; FEATURE_LEN];
    want[..6].copy_from_slice(&[0x2e, 0x0f, 1, 2, 3, 4]);
    want[6..6 + VERSION.len()].copy_from_slice(VERSION);
    assert_eq!(d.feature(0x2e), want);

    for id in [0x32, 0x34] {
        let f = d.feature(id);
        assert_eq!(f[0], id);
        assert!(f[1..].iter().all(|&b| b == 0));
    }

    let f = d.feature(0x99);
    let mut expect = [0u8; FEATURE_LEN];
    expect[0] = 0x99;
    assert_eq!(f, expect);

    // Every id is answered as the protocol's reply for a Roller whose state
    // is the identity and nothing else: no swapped loader and backup, no
    // stray Lighting or position.
    let ident = identity();
    let state = State {
        loader: ident.loader,
        backup: ident.backup,
        crc: ident.crc,
        serial: ident.serial,
        device_info: ident.device_info,
        brightness: &[],
        effects: &[],
        fader_positions: &[],
        orientation: 0,
        config: ident.config,
    };
    for id in 0..=255u8 {
        assert_eq!(
            d.feature(id),
            get_reply(Unit::Roller, id, &state),
            "id {id:#x}"
        );
    }
}

#[test]
fn a_turn_reaches_the_host() {
    let mut d = RollerDevice::new(identity());
    let mut now = 0;
    up(&mut d, &mut now);
    d.pins(0, false, false);
    d.pins(0, true, false);
    d.pins(0, true, true);
    now += 1;
    d.poll(now);
    let report = d.input_report().expect("a report");
    assert_eq!(report[6..8], [0x01, 0xff]);
    assert_eq!(d.input_report(), None);
}

#[test]
fn turns_while_the_host_is_silent_are_not_replayed() {
    let mut d = RollerDevice::new(identity());
    let mut now = 0;
    up(&mut d, &mut now);
    let mut s = Spin::new(0, |n, a, b| d.pins(n, a, b));
    for _ in 0..3 {
        s.half(true, |n, a, b| d.pins(n, a, b));
    }
    for _ in 0..150 {
        now += 1;
        d.poll(now);
    }
    assert_eq!(d.input_report(), None);
    // Turns made while the host is silent are dropped as well, not only the
    // ones made before the silence began.
    for _ in 0..3 {
        s.half(true, |n, a, b| d.pins(n, a, b));
        now += 1;
        d.poll(now);
    }
    up(&mut d, &mut now);
    assert_eq!(d.input_report(), None);
    s.half(true, |n, a, b| d.pins(n, a, b));
    assert!(d.input_report().is_some());
    assert_eq!(d.input_report(), None);
}

#[test]
fn turns_before_the_host_is_there_are_dropped() {
    let mut d = RollerDevice::new(identity());
    let mut s = Spin::new(0, |n, a, b| d.pins(n, a, b));
    for _ in 0..3 {
        s.half(true, |n, a, b| d.pins(n, a, b));
    }
    d.poll(0);
    assert_eq!(d.input_report(), None);
}

#[test]
fn a_report_is_handed_out_once() {
    let mut d = RollerDevice::new(identity());
    let mut now = 0;
    up(&mut d, &mut now);
    let mut s = Spin::new(0, |n, a, b| d.pins(n, a, b));
    s.half(true, |n, a, b| d.pins(n, a, b));
    assert!(d.input_report().is_some());
    assert_eq!(d.input_report(), None);
}

#[test]
fn a_missing_roller_number_does_nothing() {
    let mut d = RollerDevice::new(identity());
    let mut now = 0;
    up(&mut d, &mut now);
    for n in [2, 7, usize::MAX] {
        d.pins(n, false, false);
        d.pins(n, true, false);
        d.pins(n, true, true);
        d.pins(n, false, true);
        d.pins(n, false, false);
    }
    assert_eq!(d.input_report(), None);
}

// ------------------------------------------------- steps the host never takes

/// The host sends a packet and the device is polled, each millisecond, until
/// the clock reads `until` (wrapping). The link stays Up.
fn tick_to(d: &mut RollerDevice, now: &mut u32, until: u32) {
    while *now != until {
        *now = now.wrapping_add(1);
        d.sof(*now);
        d.poll(*now);
    }
}

/// A Roller whose link is Up at a clock of `start` plus a few milliseconds,
/// with `steps` steps of roller 0 waiting, polled once at the clock it
/// returns (the moment the steps have been waiting since).
fn waiting(start: u32, steps: usize) -> (RollerDevice<'static>, u32) {
    let mut d = RollerDevice::new(identity());
    let mut now = start;
    up(&mut d, &mut now);
    let mut s = Spin::new(0, |n, a, b| d.pins(n, a, b));
    for _ in 0..steps {
        s.half(true, |n, a, b| d.pins(n, a, b));
    }
    d.poll(now);
    (d, now)
}

#[test]
fn the_stale_window_is_a_tenth_of_a_second() {
    assert_eq!(ROLL_STALE_MS, 100);
}

#[test]
fn steps_the_host_never_takes_are_dropped_after_the_stale_window() {
    let (mut d, mut now) = waiting(0, 3);
    let t0 = now;
    tick_to(&mut d, &mut now, t0 + ROLL_STALE_MS);
    assert_eq!(d.input_report(), None);
}

#[test]
fn steps_are_still_there_just_inside_the_stale_window() {
    let (mut d, mut now) = waiting(0, 3);
    let t0 = now;
    tick_to(&mut d, &mut now, t0 + ROLL_STALE_MS - 1);
    assert!(d.input_report().is_some());
    assert!(d.input_report().is_some());
    assert!(d.input_report().is_some());
    assert_eq!(d.input_report(), None);
}

#[test]
fn a_host_that_collects_often_enough_loses_nothing() {
    let (mut d, mut now) = waiting(0, 20);
    let mut got = 0;
    for _ in 0..20 {
        let until = now + 50;
        tick_to(&mut d, &mut now, until);
        assert!(d.input_report().is_some(), "after {got} reports");
        got += 1;
    }
    assert_eq!(got, 20);
    assert_eq!(d.input_report(), None);
}

#[test]
fn after_a_report_the_steps_still_waiting_have_a_fresh_window() {
    let (mut d, mut now) = waiting(0, 3);
    let t0 = now;
    tick_to(&mut d, &mut now, t0 + ROLL_STALE_MS - 10);
    assert!(d.input_report().is_some());
    // 99 ms on from the report is more than 100 ms from the first poll.
    let t1 = now;
    tick_to(&mut d, &mut now, t1 + ROLL_STALE_MS - 1);
    assert!(d.input_report().is_some());
    // And the fresh window ends too: the window starts at the first poll
    // after the report, so it is out 101 ms on from the report.
    let t2 = now;
    tick_to(&mut d, &mut now, t2 + ROLL_STALE_MS + 1);
    assert_eq!(d.input_report(), None);
}

#[test]
fn the_stale_window_is_counted_across_the_wrap_of_the_clock() {
    // Starts 20 ms before the clock wraps, so the window straddles it.
    let start = u32::MAX - 20;
    let (mut d, mut now) = waiting(start, 3);
    let t0 = now;
    tick_to(&mut d, &mut now, t0.wrapping_add(ROLL_STALE_MS - 1));
    assert!(now < t0, "the clock has wrapped");
    assert!(d.input_report().is_some());

    let (mut d, mut now) = waiting(start, 3);
    let t0 = now;
    tick_to(&mut d, &mut now, t0.wrapping_add(ROLL_STALE_MS));
    assert!(now < t0, "the clock has wrapped");
    assert_eq!(d.input_report(), None);

    // A window that begins just after the wrap works as well.
    let (mut d, mut now) = waiting(0, 3);
    let t0 = now;
    tick_to(&mut d, &mut now, t0 + ROLL_STALE_MS);
    assert_eq!(d.input_report(), None);
}

#[test]
fn steps_after_an_expiry_start_a_new_window() {
    let (mut d, mut now) = waiting(0, 3);
    let t0 = now;
    tick_to(&mut d, &mut now, t0 + ROLL_STALE_MS);
    // Everything waiting has expired. Do not take a report: leave the state
    // to `poll` alone.
    let mut s = Spin::new(0, |n, a, b| d.pins(n, a, b));
    s.half(true, |n, a, b| d.pins(n, a, b));
    d.poll(now);
    let t1 = now;
    tick_to(&mut d, &mut now, t1 + ROLL_STALE_MS - 1);
    assert!(d.input_report().is_some());

    // The new window runs out like the first one.
    s.half(true, |n, a, b| d.pins(n, a, b));
    d.poll(now);
    let t2 = now;
    tick_to(&mut d, &mut now, t2 + ROLL_STALE_MS);
    assert_eq!(d.input_report(), None);
}

#[test]
fn a_step_that_arrives_just_after_an_expiry_is_not_dropped_at_once() {
    let (mut d, mut now) = waiting(0, 3);
    let t0 = now;
    tick_to(&mut d, &mut now, t0 + ROLL_STALE_MS);
    let mut s = Spin::new(0, |n, a, b| d.pins(n, a, b));
    s.half(true, |n, a, b| d.pins(n, a, b));
    let next = now + 1;
    tick_to(&mut d, &mut now, next);
    assert!(d.input_report().is_some());
}

#[test]
fn a_silent_host_still_drops_steps_before_the_stale_window_is_out() {
    let mut d = RollerDevice::new(identity());
    let mut now = 0;
    up(&mut d, &mut now);
    // Packets stop. Steps arrive 50 ms later, so the link goes Down 50 ms
    // after they began to wait, well inside their own 100 ms.
    for _ in 0..50 {
        now += 1;
        d.poll(now);
    }
    let mut s = Spin::new(0, |n, a, b| d.pins(n, a, b));
    for _ in 0..3 {
        s.half(true, |n, a, b| d.pins(n, a, b));
    }
    d.poll(now);
    for _ in 0..ROLL_STALE_MS / 2 + 1 {
        now += 1;
        d.poll(now);
    }
    assert_eq!(d.input_report(), None);
}

#[test]
fn rollers_say_whether_a_step_waits() {
    let mut r = Rollers::new();
    assert!(!r.any_waiting());
    r.pins(0, false, false);
    r.pins(0, true, false);
    assert!(!r.any_waiting());
    r.pins(0, true, true);
    assert!(r.any_waiting());
    r.report().expect("a report");
    assert!(!r.any_waiting());
    r.pins(1, false, false);
    r.pins(1, false, true);
    r.pins(1, true, true);
    assert!(r.any_waiting());
    r.clear();
    assert!(!r.any_waiting());
}
