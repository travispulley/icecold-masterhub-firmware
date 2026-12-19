//! Every LED its own (docs/per-led.md): streamed colours, timelines, and
//! the staged and live halves a commit joins.

use mh_lighting::{Keyframe, Lighting, Rgb, Timeline, TIMELINE_SLOTS};
use mh_protocol::Effect;

const DARK: Rgb = Rgb { r: 0, g: 0, b: 0 };
const RED: Rgb = Rgb { r: 200, g: 0, b: 0 };
const GREEN: Rgb = Rgb { r: 0, g: 200, b: 0 };
const BLUE: Rgb = Rgb { r: 0, g: 0, b: 200 };

/// A Knob-shaped Lighting: 9 LEDs in three Lights, every Light dark.
fn knob() -> Lighting<9, 3> {
    let mut l = Lighting::new([0..3, 3..6, 6..9]);
    for i in 0..3 {
        l.set_effect(i, Effect::Off);
    }
    l
}

fn frame<const N: usize, const L: usize>(l: &Lighting<N, L>, bus: u32) -> [Rgb; N] {
    let mut f = [Rgb::default(); N];
    l.render(bus, &mut f);
    f
}

fn steady(colour: Rgb) -> Timeline {
    Timeline::new(
        1000,
        &[Keyframe {
            at: 0,
            colour,
            fade: false,
        }],
    )
    .unwrap()
}

/// Red for the first half second, blue for the second.
fn red_then_blue() -> Timeline {
    let key = |at, colour| Keyframe {
        at,
        colour,
        fade: false,
    };
    Timeline::new(1000, &[key(0, RED), key(500, BLUE)]).unwrap()
}

#[test]
fn a_streamed_led_shows_its_colour_and_the_rest_of_its_light_keeps_the_effect() {
    let mut l = knob();
    l.set_colour(1, GREEN);
    l.set_effect(1, Effect::Static);
    l.stream(4, &[RED], false);
    let f = frame(&l, 0);
    assert_eq!(f[4], RED);
    assert_eq!([f[3], f[5]], [GREEN, GREEN]);
    assert_eq!(f[0], DARK);
}

#[test]
fn an_effect_or_a_colour_set_on_the_light_takes_no_led_from_a_stream() {
    let mut l = knob();
    l.stream(4, &[RED], false);
    l.set_colour(1, GREEN);
    l.set_effect(1, Effect::Static);
    let f = frame(&l, 0);
    assert_eq!([f[3], f[4], f[5]], [GREEN, RED, GREEN]);
}

#[test]
fn held_colours_wait_for_a_stream_without_hold_and_show_with_it() {
    let mut l = knob();
    l.stream(0, &[RED, RED], true);
    l.stream(7, &[GREEN], true);
    assert_eq!(frame(&l, 0), [DARK; 9]);
    l.stream(4, &[BLUE], false);
    let f = frame(&l, 0);
    assert_eq!([f[0], f[1], f[4], f[7]], [RED, RED, BLUE, GREEN]);
    assert_eq!([f[2], f[3], f[8]], [DARK; 3]);
}

#[test]
fn of_a_held_colour_and_a_later_one_for_the_same_led_the_later_shows() {
    let mut l = knob();
    l.stream(1, &[RED], true);
    l.stream(1, &[GREEN], true);
    l.stream(2, &[BLUE], true);
    l.stream(2, &[RED], false);
    let f = frame(&l, 0);
    assert_eq!([f[1], f[2]], [GREEN, RED]);
    // Nothing is held any more: the next stream shows only itself. LED 1 is
    // given back to its Light, and a stream for LED 2 does not bring LED 1's
    // old colour back.
    l.set_colour(0, BLUE);
    l.set_effect(0, Effect::Static);
    l.stage_effect(1, 1);
    l.commit();
    assert_eq!(frame(&l, 0)[1], BLUE);
    l.stream(2, &[RED], false);
    let f = frame(&l, 0);
    assert_eq!([f[0], f[1], f[2]], [BLUE, BLUE, RED]);
}

#[test]
fn a_stream_past_the_last_led_or_of_no_led_changes_nothing() {
    let mut l = knob();
    l.stream(8, &[RED, RED], false);
    l.stream(8, &[RED, RED], true);
    l.stream(usize::MAX, &[RED], false);
    l.stream(3, &[], false);
    assert_eq!(frame(&l, 0), [DARK; 9]);
    // And an empty stream without hold does not show what is held.
    l.stream(0, &[RED], true);
    l.stream(3, &[], false);
    l.stream(9, &[RED], false);
    assert_eq!(frame(&l, 0), [DARK; 9]);
}

#[test]
fn a_staged_timeline_is_drawn_only_after_the_commit() {
    let mut l = knob();
    l.stage_timeline(2, Some(red_then_blue()));
    l.stage_playing(4, 2, 0, &[0]);
    assert_eq!(frame(&l, 100), [DARK; 9]);
    l.commit();
    assert_eq!(frame(&l, 100)[4], RED);
    assert_eq!(frame(&l, 600)[4], BLUE);
    assert_eq!(frame(&l, 1100)[4], RED);
    assert_eq!(frame(&l, 100)[3], DARK);
}

#[test]
fn each_led_has_its_own_phase_and_the_report_its_start() {
    let mut l = knob();
    l.stage_timeline(0, Some(red_then_blue()));
    l.stage_playing(0, 0, 10_000, &[0, 500, 250]);
    l.commit();
    let f = frame(&l, 10_100);
    assert_eq!([f[0], f[1], f[2]], [RED, BLUE, RED]);
    let f = frame(&l, 10_300);
    assert_eq!([f[0], f[1], f[2]], [RED, BLUE, BLUE]);
    // Before its start the loop is read backwards from it.
    assert_eq!(frame(&l, 9_900)[0], BLUE);
}

#[test]
fn an_led_whose_slot_is_empty_is_dark() {
    let mut l = knob();
    l.set_colour(0, GREEN);
    l.set_effect(0, Effect::Static);
    l.stage_playing(1, 5, 0, &[0]);
    l.commit();
    let f = frame(&l, 0);
    assert_eq!([f[0], f[1], f[2]], [GREEN, DARK, GREEN]);
    // Emptying a slot darkens the LEDs on it, at the commit.
    l.stage_timeline(5, Some(steady(RED)));
    l.commit();
    assert_eq!(frame(&l, 0)[1], RED);
    l.stage_timeline(5, None);
    assert_eq!(frame(&l, 0)[1], RED);
    l.commit();
    assert_eq!(frame(&l, 0)[1], DARK);
}

#[test]
fn a_slot_defined_anew_changes_its_leds_only_at_the_commit() {
    let mut l = knob();
    l.stage_timeline(1, Some(steady(RED)));
    l.stage_playing(6, 1, 0, &[0, 0]);
    l.commit();
    l.stage_timeline(1, Some(steady(BLUE)));
    assert_eq!(frame(&l, 0)[6], RED);
    l.commit();
    let f = frame(&l, 0);
    assert_eq!([f[6], f[7], f[8]], [BLUE, BLUE, DARK]);
}

#[test]
fn forgetting_makes_staged_what_is_live() {
    let mut l = knob();
    l.stage_timeline(1, Some(steady(RED)));
    l.stage_playing(6, 1, 0, &[0]);
    l.commit();
    l.stage_timeline(1, Some(steady(BLUE)));
    l.stage_playing(0, 1, 0, &[0]);
    l.stage_effect(6, 1);
    l.forget();
    l.commit();
    let f = frame(&l, 0);
    assert_eq!([f[0], f[6]], [DARK, RED]);
}

#[test]
fn after_a_commit_the_next_change_is_a_difference() {
    let mut l = knob();
    l.stage_timeline(0, Some(steady(RED)));
    l.stage_playing(0, 0, 0, &[0, 0, 0]);
    l.commit();
    l.stage_timeline(1, Some(steady(BLUE)));
    l.stage_playing(1, 1, 0, &[0]);
    l.commit();
    let f = frame(&l, 0);
    assert_eq!([f[0], f[1], f[2]], [RED, BLUE, RED]);
}

#[test]
fn an_led_given_back_shows_its_lights_effect_again_at_the_commit() {
    let mut l = knob();
    l.set_colour(2, GREEN);
    l.set_effect(2, Effect::Static);
    l.stage_timeline(0, Some(steady(RED)));
    l.stage_playing(6, 0, 0, &[0]);
    l.commit();
    l.stream(7, &[BLUE], false);
    l.stage_effect(6, 2);
    let f = frame(&l, 0);
    assert_eq!([f[6], f[7], f[8]], [RED, BLUE, GREEN]);
    l.commit();
    assert_eq!(frame(&l, 0)[6..], [GREEN; 3]);
}

#[test]
fn a_stream_is_live_and_staged_at_once() {
    let mut l = knob();
    l.stage_timeline(0, Some(steady(RED)));
    // Staged for a timeline, then streamed before the commit: the stream
    // wrote the staged half too, so the commit keeps it.
    l.stage_playing(3, 0, 0, &[0, 0]);
    l.stream(3, &[BLUE], false);
    l.commit();
    let f = frame(&l, 0);
    assert_eq!([f[3], f[4]], [BLUE, RED]);
    // A commit with nothing staged gives no streamed LED back.
    l.commit();
    assert_eq!(frame(&l, 0)[3], BLUE);
    // Forgetting does not either.
    l.forget();
    l.commit();
    assert_eq!(frame(&l, 0)[3], BLUE);
}

#[test]
fn a_held_colour_becomes_a_source_only_when_it_is_shown() {
    let mut l = knob();
    l.stage_timeline(0, Some(steady(RED)));
    l.stage_playing(3, 0, 0, &[0]);
    l.stream(3, &[BLUE], true);
    l.commit();
    assert_eq!(frame(&l, 0)[3], RED);
    l.stream(8, &[GREEN], false);
    assert_eq!(frame(&l, 0)[3], BLUE);
    l.commit();
    assert_eq!(frame(&l, 0)[3], BLUE);
}

#[test]
fn the_effect_is_drawn_as_if_no_led_had_been_taken_out() {
    let mut plain: Lighting<40, 5> = Lighting::new([0..8, 8..16, 16..24, 24..32, 32..40]);
    let mut taken: Lighting<40, 5> = Lighting::new([0..8, 8..16, 16..24, 24..32, 32..40]);
    for l in [&mut plain, &mut taken] {
        l.set_effect(1, Effect::Water);
        l.set_colour(1, GREEN);
    }
    taken.stage_timeline(15, Some(steady(DARK)));
    taken.stage_playing(10, 15, 0, &[0]);
    taken.stream(19, &[DARK], false);
    taken.commit();
    for bus in [0, 150, 777, 6000, 123_456] {
        let (p, t) = (frame(&plain, bus), frame(&taken, bus));
        for led in (0..40).filter(|&i| i != 10 && i != 19) {
            assert_eq!(p[led], t[led], "LED {led} at {bus}");
        }
        assert_eq!([t[10], t[19]], [DARK, DARK]);
    }
}

#[test]
fn the_lights_brightness_scales_every_led_of_it_whatever_its_source() {
    let mut l = knob();
    l.stage_timeline(0, Some(steady(RED)));
    l.stage_playing(3, 0, 0, &[0]);
    l.stage_playing(6, 0, 0, &[0]);
    l.commit();
    l.stream(4, &[BLUE], false);
    l.set_brightness(1, 50);
    let f = frame(&l, 0);
    assert_eq!(f[3], Rgb { r: 100, g: 0, b: 0 });
    assert_eq!(f[4], Rgb { r: 0, g: 0, b: 100 });
    assert_eq!(f[6], RED);
}

#[test]
fn the_drive_limit_scales_a_frame_of_timelines_and_streams() {
    let white = Rgb {
        r: 255,
        g: 255,
        b: 255,
    };
    let mut l = knob();
    l.stage_timeline(0, Some(steady(white)));
    l.stage_playing(0, 0, 0, &[0; 5]);
    l.commit();
    l.stream(5, &[white; 4], false);
    assert_eq!(
        frame(&l, 0),
        [Rgb {
            r: 110,
            g: 110,
            b: 110
        }; 9]
    );
}

#[test]
fn staging_that_breaks_a_rule_changes_nothing() {
    assert_eq!(TIMELINE_SLOTS, 16);
    let mut l = knob();
    for i in 0..3 {
        l.set_colour(i, GREEN);
        l.set_effect(i, Effect::Static);
    }
    l.stage_timeline(16, Some(steady(RED)));
    l.stage_timeline(usize::MAX, Some(steady(RED)));
    l.stage_playing(0, 16, 0, &[0]);
    l.stage_playing(0, usize::MAX, 0, &[0]);
    l.stage_playing(8, 0, 0, &[0, 0]);
    l.stage_playing(usize::MAX, 0, 0, &[0]);
    l.stage_playing(0, 0, 0, &[]);
    // Had any of those been staged, an LED would now be dark on an empty
    // slot.
    l.commit();
    assert_eq!(frame(&l, 0), [GREEN; 9]);
    // And a giving back that breaks a rule gives nothing back.
    l.stage_timeline(0, Some(steady(RED)));
    l.stage_playing(0, 0, 0, &[0; 9]);
    l.commit();
    l.stage_effect(8, 2);
    l.stage_effect(usize::MAX, 1);
    l.stage_effect(0, 0);
    l.commit();
    assert_eq!(frame(&l, 0), [RED; 9]);
}

#[test]
#[allow(clippy::single_range_in_vec_init)] // one Light: an array of one range
fn all_sixteen_slots_hold_a_timeline_of_eight_keyframes() {
    let mut l: Lighting<22, 1> = Lighting::new([0..22]);
    l.set_effect(0, Effect::Off);
    for slot in 0..16u8 {
        let keys: Vec<Keyframe> = (0..8u16)
            .map(|k| Keyframe {
                at: k * 10,
                colour: Rgb {
                    r: slot,
                    g: k as u8,
                    b: 0,
                },
                fade: false,
            })
            .collect();
        l.stage_timeline(usize::from(slot), Timeline::new(80, &keys));
        l.stage_playing(usize::from(slot), usize::from(slot), 0, &[0]);
    }
    l.commit();
    let f = frame(&l, 75);
    for slot in 0..16u8 {
        assert_eq!(
            f[usize::from(slot)],
            Rgb {
                r: slot,
                g: 7,
                b: 0
            }
        );
    }
}
