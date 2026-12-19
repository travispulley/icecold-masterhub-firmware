use mh_lighting::{encode, wire_len, Rgb, WIRE_BYTES_PER_LED};

#[test]
fn length_is_24_per_led_plus_one() {
    assert_eq!(WIRE_BYTES_PER_LED, 24);
    assert_eq!(wire_len(22), 529);
    assert_eq!(wire_len(0), 1);
}

#[test]
fn one_led_is_green_red_blue_msb_first() {
    let mut out = [0xaa; 25];
    assert_eq!(
        encode(
            &[Rgb {
                r: 0x80,
                g: 0x01,
                b: 0xff
            }],
            &mut out
        ),
        25
    );
    assert_eq!(out[..8], [0xc0, 0xc0, 0xc0, 0xc0, 0xc0, 0xc0, 0xc0, 0xfc]); // green 01
    assert_eq!(out[8..16], [0xfc, 0xc0, 0xc0, 0xc0, 0xc0, 0xc0, 0xc0, 0xc0]); // red 80
    assert_eq!(out[16..24], [0xfc; 8]); // blue ff
    assert_eq!(out[24], 0x00);
}

#[test]
fn leds_follow_one_another() {
    let mut out = [0xaa; 49];
    let frame = [
        Rgb { r: 0, g: 0, b: 0 },
        Rgb {
            r: 255,
            g: 255,
            b: 255,
        },
    ];
    assert_eq!(encode(&frame, &mut out), 49);
    assert_eq!(out[..24], [0xc0; 24]);
    assert_eq!(out[24..48], [0xfc; 24]);
    assert_eq!(out[48], 0x00);
}

#[test]
fn a_short_buffer_is_left_untouched() {
    let mut out = [0xaa; 24];
    assert_eq!(encode(&[Rgb::default()], &mut out), 0);
    assert_eq!(out, [0xaa; 24]);
}

#[test]
fn a_longer_buffer_is_written_only_up_to_the_frame() {
    let mut out = [0xaa; 26];
    assert_eq!(encode(&[Rgb::default()], &mut out), 25);
    assert_eq!(out[..24], [0xc0; 24]);
    assert_eq!(out[24], 0x00);
    assert_eq!(out[25], 0xaa);
}

#[test]
fn an_empty_frame_is_one_zero_byte() {
    let mut out = [0xaa; 1];
    assert_eq!(encode(&[], &mut out), 1);
    assert_eq!(out, [0]);
    assert_eq!(encode(&[], &mut []), 0);
}

#[test]
fn a_huge_length_does_not_overflow() {
    assert_eq!(wire_len(usize::MAX), usize::MAX);
}
