use mh_lighting::{limit, vendor_budget, Lighting, Rgb};
use mh_protocol::Effect;

const WHITE: Rgb = Rgb {
    r: 255,
    g: 255,
    b: 255,
};
#[allow(clippy::single_range_in_vec_init)] // one Light: an array of one range
fn base() -> Lighting<22, 1> {
    Lighting::new([0..22])
}
fn frame(l: &Lighting<22, 1>, t: u32) -> [Rgb; 22] {
    let mut f = [Rgb::default(); 22];
    l.render(t, &mut f);
    f
}

#[test]
fn budget_is_the_vendors_worst_case() {
    assert_eq!(vendor_budget(22), 7260);
}
#[test]
fn all_white_is_held_to_the_budget() {
    let mut l = base();
    l.set_effect(0, Effect::Static);
    assert_eq!(
        frame(&l, 0),
        [Rgb {
            r: 110,
            g: 110,
            b: 110
        }; 22]
    );
}
#[test]
fn a_frame_within_budget_is_untouched() {
    let mut f = [Rgb::default(); 22];
    f[4] = WHITE;
    let before = f;
    limit(&mut f, vendor_budget(22));
    assert_eq!(f, before);
}
#[test]
fn limit_never_exceeds_any_budget() {
    for budget in [0u32, 1, 100, 7260] {
        let mut f = [WHITE; 22];
        limit(&mut f, budget);
        assert!(
            f.iter()
                .map(|c| c.r as u32 + c.g as u32 + c.b as u32)
                .sum::<u32>()
                <= budget
        );
    }
}
#[test]
fn brightness_scales_and_zero_is_dark() {
    let mut l = base();
    l.set_effect(0, Effect::Static);
    l.set_colour(
        0,
        Rgb {
            r: 200,
            g: 100,
            b: 50,
        },
    );
    l.set_brightness(0, 50);
    assert_eq!(
        frame(&l, 0)[7],
        Rgb {
            r: 100,
            g: 50,
            b: 25
        }
    );
    l.set_brightness(0, 0);
    assert_eq!(frame(&l, 0), [Rgb::default(); 22]);
}
#[test]
fn power_on_is_rainbow_at_full_brightness() {
    let l = base();
    assert_eq!(l.brightness(0), 100);
    let f = frame(&l, 0);
    assert_eq!(f[0], Rgb { r: 255, g: 0, b: 0 });
    assert_ne!(f[11], f[0]);
}
#[test]
fn strobe_and_spring() {
    let mut l = base();
    l.set_colour(0, Rgb { r: 9, g: 0, b: 0 });
    l.set_effect(0, Effect::Strobe);
    assert_eq!(frame(&l, 0)[0].r, 9);
    assert_eq!(frame(&l, 500)[0].r, 0);
    assert_eq!(frame(&l, 1000)[0].r, 9);
    l.set_effect(0, Effect::Spring);
    assert_eq!(frame(&l, 99)[0].r, 9);
    assert_eq!(frame(&l, 100)[0].r, 0);
}
#[test]
fn speed_100_halves_the_period() {
    let mut l = base();
    l.set_colour(0, Rgb { r: 9, g: 0, b: 0 });
    l.set_effect(0, Effect::Strobe);
    l.set_speed(100);
    assert_eq!(frame(&l, 250)[0].r, 0);
    assert_eq!(frame(&l, 500)[0].r, 9);
}
#[test]
fn breathing_is_a_triangle() {
    let mut l = base();
    l.set_colour(0, Rgb { r: 200, g: 0, b: 0 });
    l.set_effect(0, Effect::Breathing);
    assert_eq!(frame(&l, 0)[0].r, 0);
    assert_eq!(frame(&l, 750)[0].r, 100);
    assert_eq!(frame(&l, 1500)[0].r, 200);
}
#[test]
fn wave_goes_round_the_wheel() {
    let mut l = base();
    l.set_effect(0, Effect::Wave);
    assert_eq!(frame(&l, 0), [Rgb { r: 255, g: 0, b: 0 }; 22]);
    assert_eq!(frame(&l, 2000)[3], Rgb { r: 0, g: 255, b: 0 });
    assert_eq!(frame(&l, 4000)[3], Rgb { r: 0, g: 0, b: 255 });
}
#[test]
fn water_lights_every_third_led_and_moves() {
    let mut l = base();
    l.set_colour(0, Rgb { r: 9, g: 9, b: 9 });
    l.set_effect(0, Effect::Water);
    let lit = |t| {
        frame(&l, t)
            .iter()
            .enumerate()
            .filter(|(_, c)| c.r == 9)
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
    };
    assert_eq!(&lit(0)[..3], &[0, 3, 6]);
    assert_ne!(lit(150), lit(0));
    assert_eq!(lit(450), lit(0));
}
#[test]
fn cycling_and_random_step_each_second_and_random_never_repeats() {
    let mut l = base();
    l.set_effect(0, Effect::Cycling);
    l.set_brightness(0, 50); // 50 keeps yellow inside the budget
    assert_eq!(frame(&l, 0)[0], Rgb { r: 127, g: 0, b: 0 });
    assert_eq!(
        frame(&l, 1000)[0],
        Rgb {
            r: 127,
            g: 127,
            b: 0
        }
    );
    l.set_effect(0, Effect::Random);
    for step in 0..200u32 {
        assert_ne!(frame(&l, step * 1000)[0], frame(&l, (step + 1) * 1000)[0]);
    }
}
#[test]
fn out_of_range_changes_nothing() {
    let mut l = base();
    l.set_effect(0, Effect::Off);
    l.stream(21, &[WHITE, WHITE], false);
    l.set_effect(5, Effect::Static);
    l.set_brightness(9, 1);
    assert_eq!(frame(&l, 0), [Rgb::default(); 22]);
}
#[test]
fn every_effect_renders_at_the_clock_wrap() {
    for e in 0..=9u8 {
        let mut l = base();
        l.set_effect(0, Effect::try_from(e).unwrap());
        for t in [u32::MAX - 1, u32::MAX, 0] {
            let _ = frame(&l, t);
        }
    }
}

#[test]
fn effect_reads_back_what_was_set() {
    let mut l: Lighting<22, 1> = base();
    assert_eq!(l.effect(0), Effect::Rainbow);
    l.set_effect(0, Effect::Static);
    assert_eq!(l.effect(0), Effect::Static);
    assert_eq!(l.effect(1), Effect::Off);
    l.stream(0, &[WHITE], false);
    assert_eq!(l.effect(0), Effect::Static);
}
