# Every LED its own: the contract

How a host gives single LEDs a colour or a loop of colours of their own, and
has several units change at one instant. The crates implement it and a PC
tests it: `mh-protocol` parses the reports, `mh-lighting` holds the sources
and the timelines and works out the colours, and `mh-core` keeps bus time and
the commit. No unit runs it yet, because no firmware binary exists yet (see
[core.md](core.md), "What is not in it yet").

This page is the contract a host is written to, and its version is 1 (the
unit says so in its `82` reply). A change a host written to this page could
trip over raises the version.

Everything here is an addition of ours. `[vendor-behaviour]` The vendor
firmware ignores the command bytes `80` to `85`, and a host must never send
them to a unit that has not shown itself to be open firmware (see "Telling
open firmware apart" in [protocol.md](protocol.md)). They apply to the Base,
Fader and Knob. The Roller has no LEDs and takes none of them.

Multi-byte numbers are little-endian. Reports are framed as in
[protocol.md](protocol.md): an output report is `02`, the command, then the
bytes below from byte 2; an input report is `01`, the command, the payload
length in bytes 2 and 3, then the payload from byte 4. A report that breaks
any rule below is dropped whole and changes nothing. Bytes after a report's
last field are not looked at; a host sends them as 0, so that a later version
can give them a meaning.

## What a unit holds

- **Bus time**: a 32-bit count of milliseconds whose low 11 bits are always
  the USB frame number. It wraps after about 49.7 days.
- **16 timeline slots**, 0 to 15. A slot is empty or holds a period (1 to
  65535 ms) and 1 to 8 keyframes.
- **For each LED, a source**: its Light's Effect (the state at power-up), a
  timeline (slot, start and phase), or a streamed colour.
- All of the above twice: **live**, which is drawn, and **staged**, which the
  reports `83` and `84` write. A commit (`85`) copies staged to live. After a
  commit the two are equal, so the next change is written as a difference.
- All of it is in RAM. A unit that loses power starts again with every LED on
  its Light's Effect, every slot empty and bus time not set.

## Bus time

The unit reads the frame number register; it never counts start-of-frame
packets, because one can be lost. While start-of-frames arrive, each new frame
number advances bus time by the difference to the last one, modulo 2048.

Bus time is **not set** at power-up (it then counts up from the first frame
number seen), after a USB bus reset, and after 1000 ms or more without a
start-of-frame, measured by the unit's own timer. It goes on counting from
the frame number; only the high bits can no longer be trusted. Timelines keep
playing on it.

### `82` bus time (output)

| Byte | Holds |
| --- | --- |
| 2 | mode: `00` ask, `01` set |
| 3-6 | mode `01` only: the host's estimate of bus time now, `T` |

On a set the unit keeps its low 11 bits (the frame number `f`) and takes the
high bits that bring it nearest `T`: let `c = (T & !0x7ff) | f`; if `c - T` is
more than 1024, subtract 2048; if `T - c` is more than 1024, add 2048 (all
modulo 2^32). Bus time becomes `c` and counts as set. The estimate may be up to
about one second wrong either way.

Every `82` is answered with the input report below, one reply for each (up to
255 waiting to be collected). So a
host asks one unit, sets the others to what it answered plus the time that
passed, and reads each answer back as the check. A reply is built when the
host collects it, not when the `82` arrived, so it says what is true then. A
reply nobody collected before the host went away is dropped.

After a set, a commit whose time has come on the new bus time is carried out,
and one frame is drawn at once for the new bus time (rounded down to a
multiple of 20); frames then follow at every new bus time divisible by 20.

### `82` bus time (input)

Payload, 9 bytes:

| Byte | Holds |
| --- | --- |
| 4 | flags: bit 0, bus time is set; bit 1, a commit is waiting for its time |
| 5-8 | bus time when the report was built: that of the last start-of-frame, so its low 11 bits are that packet's frame number |
| 9 | commits carried out since power-up, modulo 256 |
| 10 | contract version: `01` |
| 11 | timeline slots: 16 |
| 12 | keyframes a timeline: 8 |

## `83` define a timeline (staged)

| Byte | Holds |
| --- | --- |
| 2 | slot, 0 to 15 |
| 3-4 | period in ms, 1 to 65535; 0 empties the slot |
| 5 | number of keyframes `n`, 1 to 8; 0 when the period is 0 |
| 6 onward | `n` keyframes of 6 bytes |

A keyframe is `at` (2 bytes, ms), red, green, blue, and a flags byte whose bit
0 is fade; the other bits must be 0. `at` must be less than the period and
greater than the keyframe before it. Eight keyframes end at byte 53.

An LED whose slot is empty is dark.

## `84` give LEDs a source (staged)

| Byte | Holds |
| --- | --- |
| 2 | first LED |
| 3 | count, 1 or more; the range must end within the unit's LEDs |
| 4 | source: `00` the Light's Effect, `01` a timeline |
| 5 | source `01` only: slot, 0 to 15 |
| 6-9 | source `01` only: `start`, a bus time |
| 10 onward | source `01` only: a phase in ms (2 bytes) for each LED |

With a timeline the count is at most 27, which ends at byte 63. LEDs with
different slots or starts go in different reports. Source `00` gives the LEDs
back to their Light and is how a streamed LED is given back too.

## `85` commit

| Byte | Holds |
| --- | --- |
| 2 | mode: `00` at a bus time, `01` now, `02` forget what is staged |
| 3-6 | mode `00` only: the bus time `C` |

A commit copies staged to live in one step, between two drawn frames: mode `00`
before the first frame drawn at bus time `C` or later, or before the next frame
if `C` has passed; mode `01` before the next frame. "Later" and "passed" are
judged on `bus time - C` taken as a signed 32-bit number, with the bus time of
a frame: a commit has passed when the last frame's bus time (bus time rounded
down to a multiple of 20, or that of the frame last drawn if start-of-frames
were lost and it is later) is `C` or later, and it is then carried out as the
report arrives, as mode `01` is. So the `82` reply that follows already counts
it. One commit can wait at a time: a new `85` replaces it, and a mode `01`
leaves none waiting. Mode `02` drops a waiting commit and makes staged equal
to live.

A host that wants several units to change together sends each its `83` and
`84` reports and then the same `85` with the same `C`. `C` has to be far enough
ahead for all of that to arrive: the units take one output report every 3 ms
(`[usb]`, see "USB identity" in [protocol.md](protocol.md)), so a unit that
needs 20 reports needs 60 ms and more.

## `80` streamed colours

As in [protocol.md](protocol.md): byte 2 is the first LED, byte 3 the count (1
to 20), then red, green, blue for each. Two things change:

- **Bit 7 of byte 3 means hold.** The colours are kept and not shown. The next
  `80` without the bit shows its own colours and every held one in the same
  drawn frame; where both name an LED, the later report's colour is shown. A
  held colour changes nothing until it is shown: until then the LED keeps the
  source it has. A host that never sets the bit never holds anything.
- **It acts on LEDs, not Lights.** When its colours are shown, each LED named
  takes the streamed colour as its source, live and staged, without a commit.
  The other LEDs of the Light keep theirs. (Today a write puts the whole Light
  under direct control and darkens the rest.)

## Drawing

- A frame is drawn at every bus time divisible by 20, and the time given to
  everything drawn is that bus time. If a start-of-frame is missed, the frame
  is drawn when the unit's own timer says the moment has come.
- An LED on its Light's Effect shows what the Effect draws at that bus time
  for the LED's place in the Light, as if no LED had been taken out. Two units
  with the same Effect and speed are then in step.
- An LED on a timeline shows the colour worked out below.
- Then, as in [lighting.md](lighting.md), the Light's brightness scales every
  LED of the Light, whatever its source, and the drive limit scales the frame.
- The vendor-compatible commands `2c` (Effect) and `2d` (colour) act only on
  the LEDs still on the Light's Effect and take no LED away from a timeline or
  a stream. `2e` (brightness) acts on all of them.
- When the host goes away the strip goes dark, as today. Sources, slots,
  staged changes, held colours and a waiting commit are kept; bus time becomes
  not set as described above. When the host is back one frame is drawn at
  once, for the last frame's bus time, and then frames follow at every bus
  time divisible by 20 again.

### The drive limit and a host's share

The drive limit ([lighting.md](lighting.md), "The drive limit") scales a whole
frame down when the sum of every channel of every LED is over `LEDs * 330`.
It protects the hardware and stays as it is. For a host it has one awkward
side: a frame over the limit dims every LED of the unit, so what one LED shows
would depend on what the others ask for.

A host avoids that by holding every colour it sends for one LED, a keyframe's
or a streamed one, to a total of 330 (red + green + blue): a colour over that
is multiplied by `330 / total`, each channel rounded down. A pure colour then
still reaches 255, white shows as (110, 110, 110), and no frame made of such
colours can be over the limit, so the firmware never scales it. The LEDs left
on their Light's Effect count too: the wheel's colours total 255, and a host
holds the colour it gives a Light (`2d`) to 330 in the same way. The white
step of Cycling and Random is over 330 whatever a host does, and there the
limit acts as it always has. The 330 is 110 on each channel, the figure
`[vendor-behaviour]` in lighting.md; it has not been checked against the LEDs'
measured current.

## The colour of an LED on a timeline

Whole numbers only. `T` is the frame's bus time; `start`, `phase` and the slot
are the LED's; `period` and the keyframes `k[0]` to `k[n-1]` are the slot's.

1. `d = T - start`, taken as a signed 32-bit number (so a start up to about
   24.8 days in the past or the future is read as such).
2. `pos = (d + phase) mod period`, the result from 0 to `period - 1` also when
   `d` is negative.
3. `i` is the last keyframe with `at <= pos`; if there is none, `i = n - 1`.
   `j` is the keyframe after `i`, and after the last comes the first.
4. If `n` is 1, or `k[j]` has no fade: the colour is `k[i]`'s.
5. Otherwise, with `L = (k[j].at - k[i].at) mod period` (and `L = period` if
   that is 0) and `e = (pos - k[i].at) mod period`, each channel is
   `(a * (L - e) + b * e) / L`, where `a` is `k[i]`'s value, `b` is `k[j]`'s,
   and the division drops the remainder. Every term is zero or more, so there
   is no rounding rule for negative numbers to disagree about.

A fade never goes outside the two colours it runs between, so the largest
total a timeline ever asks of an LED is that of its brightest keyframe.

### Test vectors

[`crates/mh-lighting/tests/vectors/timelines.json`](../crates/mh-lighting/tests/vectors/timelines.json)
holds eight timelines and 71 cases: bus time, start and phase in, `pos` and
the colour out, before brightness and the drive limit. An evaluator that
follows this page gives every one of them. A few, to check by hand:

| Timeline | `T` | start | phase | `pos` | Colour |
| --- | --- | --- | --- | --- | --- |
| red at 0, dark at 500, no fades, period 1000 | 499 | 0 | 0 | 499 | 255, 0, 0 |
| the same | 500 | 0 | 0 | 500 | 0, 0, 0 |
| the same | 5 | 4294967290 | 0 | 11 | 255, 0, 0 |
| the same | 0 | 2147483648 | 0 | 352 | 255, 0, 0 |
| the same | 10 | 0 | 65535 | 545 | 0, 0, 0 |
| dark at 0, (255, 128, 1) at 1500, both fades, period 3000 | 749 | 0 | 0 | 749 | 127, 63, 0 |
| the same | 1501 | 0 | 0 | 1501 | 254, 127, 0 |
| blue at 200 no fade, green at 700 fade, period 1000 | 0 | 0 | 0 | 0 | 0, 255, 0 |
| the same | 450 | 0 | 0 | 450 | 0, 127, 127 |

The vectors were made by a short reference program written from this page,
before the evaluator existed. The evaluator's tests in `mh-lighting` read the
file and give every case.

A second file checks the two sides against each other:
[`crates/mh-core/tests/vectors/host-session.json`](../crates/mh-core/tests/vectors/host-session.json)
is one session of about seven seconds recorded on the host's side, by a host
project's simulated unit and its own report builders, both written from this
page and not from the firmware's code. A test plays it to the Base: every
report must be taken, every `82` answered with the same bytes, and the same
frames drawn in the same milliseconds.
