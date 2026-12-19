# Lighting

The logic that turns "this Light shows this Effect" into one colour per LED. It
lives in the `mh-lighting` crate, has no hardware in it, and is tested on the
PC. Given the time in milliseconds it draws one frame: Effects first, then
the LEDs a host has given a colour or a timeline of their own, then
brightness, then the limit on total drive described below.

The time is bus time, the clock all units of one MasterHub share
([per-led.md](per-led.md), "Bus time"), so two units with the same Effect and
speed are in step.

All arithmetic is integer. The chip has no floating point.

## Terms

- Light: one separately set piece of Lighting. A unit with three strips has
  three Lights; each owns a range of the unit's LEDs.
- Effect: what a Light draws over time.
- Lighting: all the Lights of one unit (the Base, a Fader or a Knob).

## Power-on state

Every Light shows Rainbow, colour white, brightness 100. Speed is 50 and is
shared by all Lights of a unit.

## Effects

Every Effect is a pure function of the time, the LED's position in its Light,
the number of LEDs in the Light, the colour and the speed. These designs are
ours; they were written from a description of the result wanted.

| Effect | What it draws | Period at speed 50 |
| --- | --- | --- |
| Off | dark | |
| Static | the colour | |
| Breathing | the colour scaled by a triangle wave, dark at `t = 0`, full at half the period | 3000 ms |
| Strobe | the colour for the first half of the period, dark for the second | 1000 ms |
| Spring | as Strobe | 200 ms |
| Cycling | one of red, yellow, green, cyan, blue, magenta, white, the next each period | 1000 ms a step |
| Random | one of the same seven, picked by a hash of the step number, never the same twice running | 1000 ms a step |
| Wave | every LED the same hue; the hue goes once round the wheel | 6000 ms |
| Water | every third LED shows the colour, the pattern moving one LED each period | 150 ms a step |
| Rainbow | the whole wheel spread along the Light, turning once | 6000 ms |

Cycling, Random, Wave and Rainbow take their colours from the wheel or the list
and ignore the Light's colour.

Speed is 0 to 100. Every period is multiplied by `(150 - speed) / 100`: speed 0
is 1.5 times slower than 50, speed 100 is twice as fast. A period is never less
than 1 ms.

Random picks by hashing the step number, so the same time always draws the same
colour. Even steps use the hash directly. An odd step takes the first colour
from its own hash onward that differs from both neighbouring steps, so two
steps in a row never match and no history is kept.

### The colour wheel

1536 steps in three crossfades of 512. Step 0 is `(255, 0, 0)`, step 512 is
`(0, 255, 0)`, step 1024 is `(0, 0, 255)`. Within a crossfade one channel falls
as `255 * (512 - s) / 512` and the next is 255 minus that, so the three
channels always sum to 255.

### Brightness

Each channel is multiplied by `level / 100`, rounded down. Level 0 is dark.

## LEDs with a source of their own

Every LED takes its colour from a source. At power-up that is its Light's
Effect. A host can give single LEDs another one: a streamed colour, or a
timeline, a loop of up to eight keyframes played on bus time.
[per-led.md](per-led.md) is the contract for it: the reports, the staged and
live halves a commit joins, and the arithmetic of a timeline's colour.

What it means for drawing:

- The Light's Effect is drawn as if no LED had been taken out, so the LEDs
  still on it show what they always would.
- An Effect or a colour set on the Light takes no LED away from a stream or a
  timeline; the LED is given back with a report of its own.
- Brightness scales every LED of the Light, whatever its source, and the
  drive limit scales the whole frame.
- An LED on a timeline slot that is empty is dark.

`Lighting::stream` takes streamed colours, `stage_timeline`, `stage_playing`
and `stage_effect` write the staged half, and `commit` and `forget` join the
halves or drop what is staged. A call that names an LED or a slot that does
not exist changes nothing.

## The drive limit

After brightness, the frame is scaled down, all channels alike, until the sum
of every channel of every LED is at most `LEDs * 3 * 110`. A frame already
within that is not touched. Each channel is multiplied by `budget / sum`,
rounded down, so the result is never over.

Why it exists: the limit keeps the total drive of a frame, and with it the
LEDs' current, to a known worst case whatever a host or an Effect asks for.
That worst case is no higher than the vendor firmware's own.

`[vendor-behaviour]` On the paths checked, the vendor firmware never goes
above 110 of 255 on any channel of any LED. We use the same total, 110 on
every channel of every LED, as the budget.

One visible difference: we limit the total of the frame, not each channel.
`[vendor-behaviour]` The vendor firmware's limit is per channel. A single
saturated colour, such as pure red, can therefore go to 255 on its one channel
here and is brighter at the same brightness level. A frame of all-white LEDs
ends up at 110 per channel, as it does with the vendor firmware. The wheel
colours sum to 255 per LED, so a full Rainbow stays within the budget and is
not scaled.

## On the wire

`encode` turns a frame of colours into the bytes that drive the LED data line,
in the format described under "The LED strip" in
[hardware/base.md](hardware/base.md): per LED the bytes green, red, blue, each
most significant bit first, each bit one SPI byte (`c0` for a 0, `fc` for a
1). After the last LED our encoder sends one zero byte, because the frame
that section of base.md describes ends with one; there that byte is an
inference, not confirmed. A frame of N LEDs is `24 * N + 1` bytes
(`wire_len`); the Base's 22 LEDs make 529. `encode` returns the number of
bytes written, or 0 and writes nothing if the buffer is too short.

The byte values only mean something with the SPI settings in that file (mode 0,
most significant bit first, a 6 MHz clock, no gap between bytes). The crate
fixes the bytes; the settings belong to the code that owns the SPI.

## Trying the Effects

```
cargo run -p mh-lighting --example preview -- rainbow [--leds 22] [--speed 50]
```

Draws one Light as a row of coloured blocks in the terminal, 30 times a
second, until Ctrl-C. `--leds` is cut to 1 to 64 and `--speed` to 0 to 100.
The preview builds its Lighting with room for 64 LEDs, so the drive limit
inside the Lighting is the one for 64 LEDs. The preview then applies the
limit a second time, to the LEDs it shows, with the budget for that many LEDs,
so the row is limited as it would be on a Light of that length. With bad
arguments it prints its usage to standard error and exits 2. The effect names
are `off`, `static`, `breathing`, `strobe`, `spring`, `cycling`, `random`,
`wave`, `water`, `rainbow`.
