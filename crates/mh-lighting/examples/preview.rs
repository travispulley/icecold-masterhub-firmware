//! Draws one Light as a row of coloured blocks, 30 times a second, until
//! Ctrl-C. For judging the Effects by eye.
//!
//! cargo run -p mh-lighting --example preview -- <effect> [--leds 22] [--speed 50]

use mh_lighting::{limit, vendor_budget, Lighting, Rgb};
use mh_protocol::Effect;
use std::io::Write;
use std::time::{Duration, Instant};

const MAX_LEDS: usize = 64;

fn main() {
    let mut args = std::env::args().skip(1);
    let name = args.next().unwrap_or_default();
    let (mut leds, mut speed) = (22usize, 50u8);
    while let Some(flag) = args.next() {
        let value = args.next().and_then(|v| v.parse::<usize>().ok());
        match (flag.as_str(), value) {
            ("--leds", Some(v)) => leds = v.clamp(1, MAX_LEDS),
            ("--speed", Some(v)) => speed = v.min(100) as u8,
            _ => usage(),
        }
    }
    let Some(effect) = (0..=9u8)
        .filter_map(|e| Effect::try_from(e).ok())
        .find(|e| format!("{e:?}").eq_ignore_ascii_case(&name))
    else {
        usage();
    };

    #[allow(clippy::single_range_in_vec_init)] // one Light: an array of one range
    let mut lighting: Lighting<MAX_LEDS, 1> = Lighting::new([0..leds]);
    lighting.set_effect(0, effect);
    lighting.set_speed(speed);

    let start = Instant::now();
    let mut frame = [Rgb::default(); MAX_LEDS];
    loop {
        lighting.render(start.elapsed().as_millis() as u32, &mut frame);
        // The Lighting limits for MAX_LEDS; limit again for the LEDs shown.
        limit(&mut frame[..leds], vendor_budget(leds));
        let mut line = String::from("\r");
        for c in &frame[..leds] {
            line += &format!("\x1b[48;2;{};{};{}m  ", c.r, c.g, c.b);
        }
        print!("{line}\x1b[0m");
        std::io::stdout().flush().ok();
        std::thread::sleep(Duration::from_millis(33));
    }
}

/// Print the usage to standard error and exit 2.
fn usage() -> ! {
    eprintln!("usage: preview <off|static|breathing|strobe|spring|cycling|random|wave|water|rainbow> [--leds 22] [--speed 50]");
    std::process::exit(2);
}
