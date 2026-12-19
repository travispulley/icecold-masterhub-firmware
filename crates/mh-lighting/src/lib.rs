//! Lighting for the MasterHub's LED strips, without the hardware: given the
//! time in milliseconds it draws one frame of colours. Effects, then the LEDs
//! a host has given a colour or a timeline of their own, then brightness,
//! then a limit on the total drive. Integer arithmetic only, so it runs on a
//! chip with no floating point.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

mod budget;
mod effects;
mod timeline;
mod wire;

use core::ops::Range;
use mh_protocol::Effect;

pub use mh_protocol::TIMELINE_SLOTS;

pub use budget::{limit, vendor_budget};
pub use timeline::{Keyframe, Timeline, MAX_KEYFRAMES};
pub use wire::{encode, wire_len, WIRE_BYTES_PER_LED};

/// One LED's colour, 0 to 255 per channel; the default is dark.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rgb {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
}

const DARK: Rgb = Rgb { r: 0, g: 0, b: 0 };
const WHITE: Rgb = Rgb {
    r: 255,
    g: 255,
    b: 255,
};

#[derive(Clone, Copy)]
struct Light {
    start: usize,
    end: usize,
    effect: Effect,
    colour: Rgb,
    brightness: u8,
}

/// Where one LED takes its colour from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    /// Its Light's Effect: the state at power-up.
    Effect,
    /// The colour last streamed to it.
    Stream,
    /// A timeline: the slot, the bus time its loop began, and the LED's
    /// phase.
    Timeline { slot: u8, phase: u16, start: u32 },
}

/// The timelines and every LED's source. A Lighting holds two: the live one,
/// which is drawn, and the staged one, which a commit copies over it.
#[derive(Clone, Copy)]
struct Scene<const N: usize> {
    slots: [Option<Timeline>; TIMELINE_SLOTS],
    sources: [Source; N],
}

/// N LEDs in L Lights. Light i owns LEDs `ranges[i]`.
///
/// Each LED has a source: its Light's Effect, a streamed colour or a
/// timeline (`docs/per-led.md`). Timelines and sources are held twice, staged
/// and live; `stage_timeline`, `stage_playing` and `stage_effect` write the
/// staged half and `commit` makes it live.
pub struct Lighting<const N: usize, const L: usize> {
    lights: [Light; L],
    speed: u8,
    live: Scene<N>,
    staged: Scene<N>,
    /// The colour last streamed to each LED; read for LEDs whose source is
    /// the stream.
    streamed: [Rgb; N],
    /// Colours streamed with hold and not shown yet, and which LEDs have one.
    held: [Rgb; N],
    is_held: [bool; N],
}

impl<const N: usize, const L: usize> Lighting<N, L> {
    /// Power-on state: every Light on Rainbow, colour white, brightness 100,
    /// speed 50; every LED on its Light's Effect and every timeline slot
    /// empty. A range past LED N is cut to fit.
    pub fn new(ranges: [Range<usize>; L]) -> Self {
        let scene = Scene {
            slots: [None; TIMELINE_SLOTS],
            sources: [Source::Effect; N],
        };
        Lighting {
            lights: core::array::from_fn(|i| {
                let end = ranges[i].end.min(N);
                Light {
                    start: ranges[i].start.min(end),
                    end,
                    effect: Effect::Rainbow,
                    colour: WHITE,
                    brightness: 100,
                }
            }),
            speed: 50,
            live: scene,
            staged: scene,
            streamed: [DARK; N],
            held: [DARK; N],
            is_held: [false; N],
        }
    }

    /// Sets the Effect a Light draws on the LEDs that are still its own; an
    /// LED on a timeline or a stream keeps that source.
    pub fn set_effect(&mut self, light: usize, effect: Effect) {
        if let Some(l) = self.lights.get_mut(light) {
            l.effect = effect;
        }
    }
    /// Sets the colour a Light's Effect uses; a Light that does not exist is
    /// left alone.
    pub fn set_colour(&mut self, light: usize, colour: Rgb) {
        if let Some(l) = self.lights.get_mut(light) {
            l.colour = colour;
        }
    }

    /// `level` is 0..=100; more counts as 100.
    pub fn set_brightness(&mut self, light: usize, level: u8) {
        if let Some(l) = self.lights.get_mut(light) {
            l.brightness = level.min(100);
        }
    }

    /// `speed` is 0..=100; more counts as 100.
    pub fn set_speed(&mut self, speed: u8) {
        self.speed = speed.min(100);
    }

    /// The Effect a Light has now. `Effect::Off` for a Light that does not exist.
    pub fn effect(&self, light: usize) -> Effect {
        self.lights.get(light).map_or(Effect::Off, |l| l.effect)
    }

    /// 0 for a Light that does not exist.
    pub fn brightness(&self, light: usize) -> u8 {
        self.lights.get(light).map_or(0, |l| l.brightness)
    }

    /// The LEDs `first..first + count`, if that is one LED or more and ends
    /// within the unit's LEDs.
    fn leds(first: usize, count: usize) -> Option<Range<usize>> {
        let end = first.checked_add(count)?;
        (count > 0 && end <= N).then_some(first..end)
    }

    /// Streamed colours for the LEDs from `first` on. Without `hold` they are
    /// shown from the next frame, together with every colour held before, and
    /// each LED shown takes the stream as its source, live and staged at
    /// once, with no commit. With `hold` they are kept and nothing changes
    /// yet. Colours for no LED, or for LEDs past the last one, change nothing
    /// and show nothing held.
    pub fn stream(&mut self, first: usize, colours: &[Rgb], hold: bool) {
        let Some(leds) = Self::leds(first, colours.len()) else {
            return;
        };
        self.held[leds.clone()].copy_from_slice(colours);
        self.is_held[leds].fill(true);
        if hold {
            return;
        }
        for led in 0..N {
            if core::mem::take(&mut self.is_held[led]) {
                self.streamed[led] = self.held[led];
                self.live.sources[led] = Source::Stream;
                self.staged.sources[led] = Source::Stream;
            }
        }
    }

    /// Stages a timeline for a slot, or with `None` an empty slot. A slot
    /// past the last one is ignored.
    pub fn stage_timeline(&mut self, slot: usize, timeline: Option<Timeline>) {
        if let Some(s) = self.staged.slots.get_mut(slot) {
            *s = timeline;
        }
    }

    /// Stages a timeline as the source of the LEDs from `first` on, one for
    /// each phase: the slot it is in, the bus time its loop began and each
    /// LED's own phase in milliseconds. Nothing is staged for no LED, for
    /// LEDs past the last one or for a slot past the last one.
    pub fn stage_playing(&mut self, first: usize, slot: usize, start: u32, phases: &[u16]) {
        let Some(leds) = Self::leds(first, phases.len()) else {
            return;
        };
        if slot >= TIMELINE_SLOTS {
            return;
        }
        for (source, &phase) in self.staged.sources[leds].iter_mut().zip(phases) {
            *source = Source::Timeline {
                slot: slot as u8,
                phase,
                start,
            };
        }
    }

    /// Stages `count` LEDs from `first` on as their Light's own again: how an
    /// LED on a timeline or a stream is given back. Nothing is staged for no
    /// LED or for LEDs past the last one.
    pub fn stage_effect(&mut self, first: usize, count: usize) {
        if let Some(leds) = Self::leds(first, count) {
            self.staged.sources[leds].fill(Source::Effect);
        }
    }

    /// Makes what is staged live, in one step. The two are then equal, so
    /// the next change is staged as a difference.
    pub fn commit(&mut self) {
        self.live = self.staged;
    }

    /// Drops what is staged: staged becomes what is live.
    pub fn forget(&mut self) {
        self.staged = self.live;
    }

    /// The frame at bus time `bus`. Each Light's Effect is drawn over all of
    /// its LEDs, so an LED still on the Effect shows what it would if none
    /// had been taken out; then each LED on a stream or a timeline takes its
    /// own colour (dark on an empty slot); then each Light's brightness
    /// scales its LEDs whatever their source; then `limit(vendor_budget(N))`.
    pub fn render(&self, bus: u32, out: &mut [Rgb; N]) {
        out.fill(DARK);
        for l in &self.lights {
            effects::render_light(
                l.effect,
                bus,
                l.colour,
                self.speed,
                &mut out[l.start..l.end],
            );
        }
        for (led, source) in self.live.sources.iter().enumerate() {
            match *source {
                Source::Effect => {}
                Source::Stream => out[led] = self.streamed[led],
                Source::Timeline { slot, phase, start } => {
                    out[led] = self.live.slots[usize::from(slot)]
                        .map_or(DARK, |t| t.colour_at(bus, start, phase));
                }
            }
        }
        for l in self.lights.iter().filter(|l| l.brightness < 100) {
            for c in &mut out[l.start..l.end] {
                let s = |v: u8| (v as u32 * l.brightness as u32 / 100) as u8;
                *c = Rgb {
                    r: s(c.r),
                    g: s(c.g),
                    b: s(c.b),
                };
            }
        }
        limit(out, vendor_budget(N));
    }
}
