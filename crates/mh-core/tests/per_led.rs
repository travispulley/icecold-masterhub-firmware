//! Every LED its own on the Base (docs/per-led.md): bus time over USB,
//! frames drawn on it, and the commit that makes staged changes live.

use mh_core::{Applied, Device, Identity, Leds, Orientation};
use mh_lighting::{Lighting, Rgb};
use mh_protocol::{Ignored, Image, REPORT_LEN};

const DARK: Rgb = Rgb { r: 0, g: 0, b: 0 };
const RED: Rgb = Rgb { r: 200, g: 0, b: 0 };
const BLUE: Rgb = Rgb { r: 0, g: 0, b: 200 };

fn identity() -> Identity<'static> {
    Identity {
        loader: Image::default(),
        backup: Image::default(),
        crc: [1, 2, 3, 4],
        serial: b"TESTSERIAL0000000001",
        device_info: 20,
        config: &[0; 16],
    }
}

/// A 64-byte output report starting with `head`, zero filled.
fn report(head: &[u8]) -> [u8; REPORT_LEN] {
    let mut r = [0u8; REPORT_LEN];
    r[..head.len()].copy_from_slice(head);
    r
}

/// `83`: one colour, steady, in `slot`.
fn steady(slot: u8, c: Rgb) -> [u8; REPORT_LEN] {
    report(&[2, 0x83, slot, 0xe8, 0x03, 1, 0, 0, c.r, c.g, c.b, 0])
}

/// `84`: LED `led` plays the timeline in `slot`, begun at bus time 0.
fn plays(led: u8, slot: u8) -> [u8; REPORT_LEN] {
    report(&[2, 0x84, led, 1, 1, slot])
}

/// `85`: commit at bus time `c`.
fn commit_at(c: u32) -> [u8; REPORT_LEN] {
    let mut r = report(&[2, 0x85, 0]);
    r[3..7].copy_from_slice(&c.to_le_bytes());
    r
}

const COMMIT_NOW: [u8; 3] = [2, 0x85, 1];
const FORGET: [u8; 3] = [2, 0x85, 2];
const ASK: [u8; 3] = [2, 0x82, 0];

/// `82`: set bus time to the estimate `t`.
fn set(t: u32) -> [u8; REPORT_LEN] {
    let mut r = report(&[2, 0x82, 1]);
    r[3..7].copy_from_slice(&t.to_le_bytes());
    r
}

/// What an `82` reply says.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
struct Reply {
    set: bool,
    waiting: bool,
    time: u32,
    commits: u8,
}

/// A Base and the host it is plugged into, one millisecond at a time. The
/// unit's own clock starts at `local`; the host's frame number is `skew`
/// ahead of the number of milliseconds gone.
struct Bench {
    d: Device<'static, 22, 1>,
    /// Milliseconds gone since the start.
    gone: u32,
    local: u32,
    skew: u32,
    /// Every frame drawn: the millisecond it was drawn in, and the frame.
    drawn: Vec<(u32, [Rgb; 22])>,
    blacks: usize,
}

impl Bench {
    fn new(local: u32, skew: u32) -> Self {
        Bench {
            d: Device::base(identity()),
            gone: 0,
            local,
            skew,
            drawn: Vec::new(),
            blacks: 0,
        }
    }

    /// A Base whose Light is dark, so only LEDs with a source of their own
    /// show.
    fn dark(local: u32, skew: u32) -> Self {
        let mut b = Bench::new(local, skew);
        b.send(&[2, 0x2c, 0, 0, 0]).unwrap();
        b
    }

    fn poll(&mut self) {
        let mut f = [Rgb { r: 9, g: 9, b: 9 }; 22];
        match self.d.poll(self.local.wrapping_add(self.gone), &mut f) {
            Leds::Draw => self.drawn.push((self.gone, f)),
            Leds::Black => self.blacks += 1,
            Leds::Hold => {}
        }
        self.gone += 1;
    }

    /// `ms` milliseconds with the host there: a packet, then a poll, each.
    fn run(&mut self, ms: u32) {
        for _ in 0..ms {
            let frame = (self.gone.wrapping_add(self.skew) & 0x7ff) as u16;
            self.d.sof(self.local.wrapping_add(self.gone), frame);
            self.poll();
        }
    }

    /// `ms` milliseconds in which no packet reaches the unit.
    fn silent(&mut self, ms: u32) {
        for _ in 0..ms {
            self.poll();
        }
    }

    fn send(&mut self, bytes: &[u8]) -> Result<Applied, Ignored> {
        self.d.output_report(&report(bytes))
    }

    /// The next input report, which must be an `82` reply.
    fn reply(&mut self) -> Reply {
        let r = self.d.input_report().expect("a reply is waiting");
        assert_eq!(r[..4], [0x01, 0x82, 9, 0], "an 82 reply of 9 bytes");
        assert_eq!(r[10..13], [1, 16, 8], "version, slots, keyframes");
        assert!(r[13..].iter().all(|&b| b == 0));
        assert_eq!(r[4] & !3, 0, "only two flags");
        Reply {
            set: r[4] & 1 != 0,
            waiting: r[4] & 2 != 0,
            time: u32::from_le_bytes([r[5], r[6], r[7], r[8]]),
            commits: r[9],
        }
    }

    fn ask(&mut self) -> Reply {
        assert_eq!(self.send(&ASK), Ok(Applied::BusTime));
        self.reply()
    }

    /// The milliseconds in which a frame was drawn.
    fn draw_times(&self) -> Vec<u32> {
        self.drawn.iter().map(|(at, _)| *at).collect()
    }

    /// LED `led` in the last frame drawn.
    fn led(&self, led: usize) -> Rgb {
        self.drawn.last().expect("a frame was drawn").1[led]
    }

    /// LED `led` in the frame drawn in millisecond `at`.
    fn led_at(&self, at: u32, led: usize) -> Rgb {
        let (_, f) = self.drawn.iter().find(|(t, _)| *t == at).expect("a frame");
        f[led]
    }
}

#[test]
fn frames_are_drawn_at_bus_times_divisible_by_20() {
    // Bus time counts from the first frame number seen, 7: it is 7 ahead.
    let mut b = Bench::new(1000, 7);
    b.run(60);
    // One frame at once when the host arrives, then on the grid.
    assert_eq!(b.draw_times(), [0, 13, 33, 53]);
}

#[test]
#[allow(clippy::single_range_in_vec_init)] // one Light, LEDs 0..22
fn everything_drawn_is_given_the_frames_bus_time_not_the_units_own() {
    let mut b = Bench::new(77_000, 7);
    b.run(31);
    // The last packet carried frame number 37. Set near 5 000 000.
    assert_eq!(b.send(&set(5_000_000)), Ok(Applied::BusTime));
    assert_eq!(b.reply().time, 2441 * 2048 + 37);
    b.run(40);
    let rainbow = |bus: u32| {
        let mut f = [DARK; 22];
        Lighting::<22, 1>::new([0..22]).render(bus, &mut f);
        f
    };
    let frames: Vec<_> = b.drawn.iter().map(|(at, f)| (*at, *f)).collect();
    assert_eq!(
        frames,
        [
            (0, rainbow(0)),
            (13, rainbow(20)),
            // At once on the new bus time, then on its grid: 4 999 205 was
            // millisecond 30, so 4 999 220 is millisecond 45.
            (31, rainbow(4_999_200)),
            (45, rainbow(4_999_220)),
            (65, rainbow(4_999_240)),
        ]
    );
    assert_ne!(rainbow(4_999_200), rainbow(4_999_220));
}

#[test]
fn an_ask_is_answered_once_with_bus_time_as_it_is() {
    let mut b = Bench::new(500, 7);
    b.run(10);
    assert_eq!(
        b.ask(),
        Reply {
            set: false,
            waiting: false,
            time: 16,
            commits: 0
        }
    );
    assert_eq!(b.d.input_report(), None);
    b.run(5);
    assert_eq!(b.ask().time, 21);
}

#[test]
fn a_set_is_answered_with_the_new_bus_time_and_keeps_the_frame_number() {
    let mut b = Bench::new(500, 2000);
    b.run(1); // frame number 2000
    assert_eq!(b.send(&set(2441 * 2048 + 10)), Ok(Applied::BusTime));
    assert_eq!(
        b.reply(),
        Reply {
            set: true,
            waiting: false,
            time: 2441 * 2048 - 48,
            commits: 0
        }
    );
    b.run(100);
    assert_eq!(b.ask().time, 2441 * 2048 + 52);
}

#[test]
fn every_82_gets_a_reply_of_its_own() {
    let mut b = Bench::new(0, 0);
    b.run(5);
    b.send(&ASK).unwrap();
    b.send(&set(100_000)).unwrap();
    b.send(&ASK).unwrap();
    // Each is built when it is taken, so all three say what is true then.
    for _ in 0..3 {
        assert!(b.reply().set);
    }
    assert_eq!(b.d.input_report(), None);
}

#[test]
fn a_reply_goes_out_before_a_waiting_tilt_report() {
    let mut b = Bench::new(0, 0);
    b.run(5);
    b.d.set_orientation(Orientation::Horizontal);
    b.send(&ASK).unwrap();
    assert_eq!(b.d.input_report().unwrap()[1], 0x82);
    assert_eq!(b.d.input_report().unwrap()[1], 0x2b);
}

#[test]
fn replies_nobody_took_are_dropped_when_the_host_goes() {
    let mut b = Bench::new(0, 0);
    b.run(5);
    b.send(&ASK).unwrap();
    b.silent(150);
    assert_eq!(b.blacks, 1);
    assert_eq!(b.d.input_report(), None);
}

#[test]
fn what_is_staged_is_drawn_after_a_commit_now() {
    let mut b = Bench::dark(0, 0);
    b.run(30);
    assert_eq!(b.send(&steady(3, RED)), Ok(Applied::Lighting));
    assert_eq!(b.send(&plays(5, 3)), Ok(Applied::Lighting));
    b.run(100);
    assert!(b.drawn.iter().all(|(_, f)| *f == [DARK; 22]));
    assert_eq!(b.ask().commits, 0);
    assert_eq!(b.send(&COMMIT_NOW), Ok(Applied::Lighting));
    assert_eq!(
        b.ask(),
        Reply {
            set: false,
            waiting: false,
            time: 129,
            commits: 1
        }
    );
    b.run(20);
    let mut want = [DARK; 22];
    want[5] = RED;
    assert_eq!(b.drawn.last().unwrap().1, want);
}

#[test]
fn a_commit_at_a_bus_time_comes_before_the_first_frame_at_or_after_it() {
    let mut b = Bench::dark(40_000, 0);
    b.run(900);
    b.send(&steady(0, RED)).unwrap();
    b.send(&plays(0, 0)).unwrap();
    assert_eq!(b.send(&commit_at(1005)), Ok(Applied::Lighting));
    let asked = b.ask();
    assert!(asked.waiting && asked.commits == 0);
    b.run(200);
    assert_eq!(b.led_at(980, 0), DARK);
    assert_eq!(b.led_at(1000, 0), DARK);
    assert_eq!(b.led_at(1020, 0), RED);
    assert_eq!(b.led(0), RED);
    let asked = b.ask();
    assert!(!asked.waiting && asked.commits == 1);

    // A commit time that is a frame's own bus time is that frame's.
    let mut b = Bench::dark(40_000, 0);
    b.run(900);
    b.send(&steady(0, RED)).unwrap();
    b.send(&plays(0, 0)).unwrap();
    b.send(&commit_at(1000)).unwrap();
    b.run(200);
    assert_eq!(b.led_at(980, 0), DARK);
    assert_eq!(b.led_at(1000, 0), RED);
}

#[test]
fn a_commit_whose_time_has_passed_is_carried_out_before_the_next_frame() {
    let mut b = Bench::dark(0, 0);
    b.run(506); // the last packet: bus time 505, the last frame's: 500
    b.send(&steady(0, RED)).unwrap();
    b.send(&plays(0, 0)).unwrap();
    b.send(&commit_at(100)).unwrap();
    let asked = b.ask();
    assert!(!asked.waiting && asked.commits == 1);
    b.run(20);
    assert_eq!(b.led(0), RED);

    // Passed is judged on the last frame's bus time, 500: a commit at 501
    // waits for the frame at 520.
    b.send(&steady(0, BLUE)).unwrap();
    b.send(&commit_at(521)).unwrap();
    assert!(b.ask().waiting);
    b.run(20); // up to bus time 545: the frames at 520 and 540
    assert_eq!(b.led_at(520, 0), RED);
    assert_eq!(b.led_at(540, 0), BLUE);
}

#[test]
fn later_and_passed_are_judged_as_a_signed_32_bit_difference() {
    let mut b = Bench::dark(0, 0);
    b.run(101); // bus time 100
    b.send(&steady(0, RED)).unwrap();
    b.send(&plays(0, 0)).unwrap();
    // Almost half the clock's range ahead: it waits.
    b.send(&commit_at(100 + 0x7fff_ffff)).unwrap();
    assert!(b.ask().waiting);
    // Half the range behind and more: it has passed.
    b.send(&commit_at(100u32.wrapping_sub(0x7fff_ffff)))
        .unwrap();
    let asked = b.ask();
    assert!(!asked.waiting && asked.commits == 1);
}

#[test]
fn a_new_commit_replaces_the_one_that_waits() {
    let mut b = Bench::dark(0, 0);
    b.run(100);
    b.send(&steady(0, RED)).unwrap();
    b.send(&plays(0, 0)).unwrap();
    b.send(&commit_at(200)).unwrap();
    b.send(&commit_at(400)).unwrap();
    b.run(250); // to bus time 349
    assert_eq!(b.led(0), DARK);
    assert!(b.ask().waiting);
    b.send(&commit_at(360)).unwrap();
    b.run(50);
    assert_eq!(b.led_at(340, 0), DARK);
    assert_eq!(b.led_at(360, 0), RED);
    assert_eq!(b.ask().commits, 1);
}

#[test]
fn a_commit_now_takes_the_place_of_one_that_waits() {
    let mut b = Bench::dark(0, 0);
    b.run(100);
    b.send(&steady(0, RED)).unwrap();
    b.send(&plays(0, 0)).unwrap();
    b.send(&commit_at(5000)).unwrap();
    b.send(&COMMIT_NOW).unwrap();
    let asked = b.ask();
    assert!(!asked.waiting && asked.commits == 1);
    b.run(20);
    assert_eq!(b.led(0), RED);
}

#[test]
fn forgetting_drops_the_waiting_commit_and_what_is_staged() {
    let mut b = Bench::dark(0, 0);
    b.run(100);
    b.send(&steady(0, RED)).unwrap();
    b.send(&plays(0, 0)).unwrap();
    b.send(&commit_at(200)).unwrap();
    assert_eq!(b.send(&FORGET), Ok(Applied::Lighting));
    let asked = b.ask();
    assert!(!asked.waiting && asked.commits == 0);
    b.run(200);
    assert_eq!(b.led(0), DARK);
    // Nothing is staged any more: a commit now changes nothing drawn.
    b.send(&COMMIT_NOW).unwrap();
    b.run(40);
    assert_eq!(b.led(0), DARK);
    assert_eq!(b.ask().commits, 1);
}

#[test]
fn commits_are_counted_modulo_256() {
    let mut b = Bench::new(0, 0);
    b.run(5);
    for _ in 0..255 {
        b.send(&COMMIT_NOW).unwrap();
    }
    assert_eq!(b.ask().commits, 255);
    b.send(&COMMIT_NOW).unwrap();
    assert_eq!(b.ask().commits, 0);
}

#[test]
fn a_frame_is_drawn_on_time_by_the_units_own_timer_when_packets_are_lost() {
    let mut b = Bench::new(9000, 0);
    b.run(15);
    b.silent(10); // bus times 15 to 24: no packet
    b.run(20);
    assert_eq!(b.draw_times(), [0, 20, 40]);
    // And bus time is the frame number's again once packets are back.
    assert_eq!(b.ask().time, 44);
}

#[test]
fn a_bus_reset_makes_bus_time_not_set() {
    let mut b = Bench::new(0, 0);
    b.run(10);
    b.send(&set(700_000)).unwrap();
    assert!(b.reply().set);
    b.d.bus_reset();
    let asked = b.ask();
    assert!(!asked.set);
    b.run(10);
    assert_eq!(b.ask().time, asked.time + 10);
}

#[test]
fn a_short_silence_keeps_bus_time_set_and_a_second_of_it_does_not() {
    let mut b = Bench::dark(0, 0);
    b.run(10);
    b.send(&set(700_000)).unwrap();
    let at = b.reply().time;
    b.send(&steady(0, RED)).unwrap();
    b.send(&plays(7, 0)).unwrap();
    b.send(&COMMIT_NOW).unwrap();
    b.run(40);
    assert_eq!((b.led(7), b.blacks), (RED, 0));

    // 998 ms with no packet, then one: 999 ms from packet to packet.
    b.silent(998);
    assert_eq!(b.blacks, 1);
    b.run(1);
    let asked = b.ask();
    assert!(asked.set);
    assert_eq!(asked.time, at + 40 + 999);
    // The LED kept its source through the dark.
    assert_eq!(b.led(7), RED);

    // 1000 ms from packet to packet: not set, and still counting.
    b.silent(999);
    b.run(1);
    let asked = b.ask();
    assert!(!asked.set);
    assert_eq!(asked.time, at + 40 + 999 + 1000);
    assert_eq!((b.led(7), b.blacks), (RED, 2));
}

#[test]
fn streamed_colours_are_held_and_shown_together() {
    let mut b = Bench::dark(0, 0);
    b.run(30);
    assert_eq!(
        b.send(&[2, 0x80, 2, 0x81, 200, 0, 0]),
        Ok(Applied::Lighting)
    );
    b.run(40);
    assert_eq!(b.led(2), DARK);
    assert_eq!(b.send(&[2, 0x80, 9, 1, 0, 0, 200]), Ok(Applied::Lighting));
    b.run(20);
    assert_eq!((b.led(2), b.led(9), b.led(3)), (RED, BLUE, DARK));
}

#[test]
fn an_effect_set_on_the_light_leaves_a_streamed_led_and_a_timeline_led_alone() {
    let mut b = Bench::dark(0, 0);
    b.run(30);
    b.send(&[2, 0x80, 2, 1, 200, 0, 0]).unwrap();
    b.send(&steady(0, BLUE)).unwrap();
    b.send(&plays(4, 0)).unwrap();
    b.send(&COMMIT_NOW).unwrap();
    // Static, in a colour of its own.
    b.send(&[2, 0x2d, 0, 0, 0, 50, 0]).unwrap();
    b.send(&[2, 0x2c, 0, 0, 1]).unwrap();
    b.run(20);
    let green = Rgb { r: 0, g: 50, b: 0 };
    assert_eq!((b.led(2), b.led(3), b.led(4)), (RED, green, BLUE));
    // Given back, both are the Light's again at the commit.
    assert_eq!(b.send(&[2, 0x84, 0, 22, 0]), Ok(Applied::Lighting));
    b.run(20);
    assert_eq!((b.led(2), b.led(4)), (RED, BLUE));
    b.send(&COMMIT_NOW).unwrap();
    b.run(20);
    assert_eq!(b.drawn.last().unwrap().1, [green; 22]);
    // Brightness reaches every LED whatever its source.
    b.send(&[2, 0x80, 2, 1, 200, 0, 0]).unwrap();
    b.send(&[2, 0x2e, 0, 0, 50]).unwrap();
    b.run(20);
    assert_eq!(b.led(2), Rgb { r: 100, g: 0, b: 0 });
    assert_eq!(b.led(3), Rgb { r: 0, g: 25, b: 0 });
}

#[test]
fn phases_shift_each_led_of_one_report() {
    let mut b = Bench::dark(0, 0);
    b.run(10);
    // Red for half a second, then blue.
    let mut tl = report(&[2, 0x83, 1, 0xe8, 0x03, 2]);
    tl[6..12].copy_from_slice(&[0, 0, 200, 0, 0, 0]);
    tl[12..18].copy_from_slice(&[0xf4, 0x01, 0, 0, 200, 0]);
    b.send(&tl).unwrap();
    // LEDs 20 and 21, begun at bus time 100, phases 0 and 500.
    b.send(&[2, 0x84, 20, 2, 1, 1, 100, 0, 0, 0, 0, 0, 0xf4, 0x01])
        .unwrap();
    b.send(&COMMIT_NOW).unwrap();
    b.run(700);
    assert_eq!((b.led_at(200, 20), b.led_at(200, 21)), (RED, BLUE));
    assert_eq!((b.led_at(700, 20), b.led_at(700, 21)), (BLUE, RED));
    // Before its start the loop runs as if it had always been going.
    assert_eq!((b.led_at(20, 20), b.led_at(20, 21)), (BLUE, RED));
}

#[test]
fn two_units_with_clocks_of_their_own_draw_the_same_frames_at_the_same_moments() {
    // The same host, so the same frame numbers; different clocks, and the
    // second unit was plugged in later and has seen other things.
    let mut a = Bench::new(12, 300);
    let mut z = Bench::new(4_000_000_000, 300);
    z.send(&[2, 0x30, 50]).unwrap();
    for b in [&mut a, &mut z] {
        b.run(50);
        // A host's estimate, a little off for each, as it would be.
        let estimate = 90_000_000 + if b.local == 12 { 0 } else { 180 };
        b.send(&set(estimate)).unwrap();
        b.send(&steady(2, RED)).unwrap();
        b.send(&[2, 0x84, 0, 3, 1, 2, 0, 0, 0, 0, 0, 0, 100, 0, 200, 0])
            .unwrap();
    }
    let (ra, rz) = (a.reply(), z.reply());
    assert_eq!(ra.time, rz.time);
    let commit = ra.time + 80;
    for b in [&mut a, &mut z] {
        b.send(&commit_at(commit)).unwrap();
        b.run(400);
    }
    assert_eq!(a.drawn[2..], z.drawn[2..]);
    assert!(a.drawn.len() > 20);
    assert_eq!(a.ask().commits, 1);
}

#[test]
fn a_report_that_breaks_a_rule_is_dropped_whole_and_gets_no_reply() {
    let mut b = Bench::dark(0, 0);
    b.run(10);
    assert_eq!(b.send(&[2, 0x82, 2]), Err(Ignored::BadMode));
    assert_eq!(b.d.input_report(), None);
    assert_eq!(b.send(&steady(16, RED)), Err(Ignored::BadSlot));
    assert_eq!(b.send(&plays(22, 0)), Err(Ignored::BadLedRange));
    assert_eq!(b.send(&plays(0, 16)), Err(Ignored::BadSlot));
    assert_eq!(b.send(&[2, 0x84, 0, 1, 2]), Err(Ignored::BadSource));
    assert_eq!(b.send(&[2, 0x85, 3]), Err(Ignored::BadMode));
    assert_eq!(
        b.send(&[2, 0x83, 0, 10, 0, 1, 10, 0, 1, 1, 1, 0]),
        Err(Ignored::BadTimeline)
    );
    b.send(&COMMIT_NOW).unwrap();
    b.run(40);
    assert!(b.drawn.iter().all(|(_, f)| *f == [DARK; 22]));
}

#[test]
fn passed_is_judged_on_the_last_frame_drawn_when_packets_were_lost() {
    let mut b = Bench::dark(0, 0);
    b.run(101); // packets up to bus time 100
    b.silent(25); // the unit's own timer draws the frame at 120
    assert_eq!(b.draw_times().last(), Some(&120));
    b.send(&steady(0, RED)).unwrap();
    b.send(&plays(0, 0)).unwrap();
    // The frame at 120 has been drawn, so a commit at 120 has passed: it is
    // carried out as it arrives, and the reply already counts it.
    b.send(&commit_at(120)).unwrap();
    let asked = b.ask();
    assert!(!asked.waiting && asked.commits == 1);
}

#[test]
fn frames_commits_and_timelines_carry_on_across_the_end_of_the_32_bits() {
    // The unit's own clock wraps during the test as well.
    let mut b = Bench::dark(u32::MAX - 150, 1900);
    b.run(10);
    b.send(&set(u32::MAX - 138)).unwrap();
    let at = b.reply().time;
    assert_eq!(at, u32::MAX - 138);
    // Bus time is `at` in millisecond 9, so it is 0 in this millisecond.
    let wrap = 9 + at.wrapping_neg();
    assert_eq!(wrap, 148);
    // Red for the first half second of each second, blue for the second,
    // begun 300 ms before the wrap; and a commit 40 ms after it.
    let mut tl = report(&[2, 0x83, 1, 0xe8, 0x03, 2]);
    tl[6..12].copy_from_slice(&[0, 0, 200, 0, 0, 0]);
    tl[12..18].copy_from_slice(&[0xf4, 0x01, 0, 0, 200, 0]);
    b.send(&tl).unwrap();
    let mut src = report(&[2, 0x84, 4, 1, 1, 1]);
    src[6..10].copy_from_slice(&300u32.wrapping_neg().to_le_bytes());
    b.send(&src).unwrap();
    b.send(&commit_at(40)).unwrap();
    assert!(b.ask().waiting);
    b.run(wrap + 400);
    // A frame at bus time 0, and every 20 ms from it.
    let times = b.draw_times();
    for after in [0, 20, 40, 60, 200, 380] {
        assert!(times.contains(&(wrap + after)), "a frame {after} ms after");
    }
    // The last frame before the wrap is at 2^32 - 16: 16 ms before.
    assert!(times.contains(&(wrap - 16)) && !times.contains(&(wrap - 10)));
    // The commit came with the frame at 40, not before.
    assert_eq!(b.led_at(wrap - 16, 4), DARK);
    assert_eq!(b.led_at(wrap + 20, 4), DARK);
    // 340 ms into the loop at bus time 40: red; blue from 500, at bus 200.
    assert_eq!(b.led_at(wrap + 40, 4), RED);
    assert_eq!(b.led_at(wrap + 180, 4), RED);
    assert_eq!(b.led_at(wrap + 200, 4), BLUE);
    let asked = b.ask();
    assert!(asked.set && !asked.waiting && asked.commits == 1);
    assert_eq!(asked.time, 409);
}
