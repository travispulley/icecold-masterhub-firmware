# Protocol: the Base, Fader, Knob and Roller

How a host talks to the Base, Fader, Knob and Roller over USB HID, as
implemented in `crates/mh-protocol`. Tags follow [provenance.md](provenance.md).

## Reports

`[usb]` The Base, Fader and Knob each take a 64-byte output report (id 2) and
send a 64-byte input report (id 1), and so does the Roller. Feature reports are
32 bytes. Output report byte 0 is `02` and byte 1 is the command.

A report that is too short, is not an output report, names an unknown command,
is addressed to another unit, has an index out of range or has a mode byte
that is not known (`81`, `82`, `85`) is dropped, and so is one that breaks a
rule of its own (the timeline rules of `83`, the source byte of `84`). The
parser never panics on any input.

Units are addressed by a target byte: Base `00`, Fader `01`, Knob `02`. Where a
command takes a Light, `ff` means every Light of that unit.

`[usb]` The Base has 1 Light, the Fader 5 and the Knob 3 (the counts in `32`
and `34`). `[vendor-behaviour]` The Base has 22 LEDs, the Fader 40 and the Knob
9.

## Lighting commands

`[usb]` These are the vendor-compatible reports.

- `2c` sets an Effect. Byte 2 is the target, byte 3 the Light (or `ff`), byte 4
  the Effect (0 to 9: off, static, breathing, strobe, spring, cycling, random,
  wave, water, rainbow). Byte 5 is a save flag.
- `2d` sets a colour. Bytes 2 and 3 as above, bytes 4 to 6 are red, green and
  blue, byte 7 is a save flag.
- `2e` sets brightness. Bytes 2 and 3 as above, byte 4 is the level. A level
  over 100 is read as 100. 0 is kept and means dark.
- `30` sets the Effect speed. Byte 2 is the speed; over 100 is read as 100.
- `2f` is the same as `30` on the Fader and Knob.

## Stage 1 omissions

- The save byte in `2c` and `2d` is accepted and ignored. Nothing is saved in
  stage 1.
- `2f` on the Base is refused. On the other units it sets the Effect speed.

## Refused commands

`[vendor-behaviour]` These vendor service commands are recognised and refused,
not carried out: `2a`, `2b`, `31`, `32`, `33`, `49`, `4a`, and `2f` on the
Base. The parser reports them as `Refused` with the command byte.

## Streamed colours `80`

This one is an addition of ours; `[vendor-behaviour]` the vendor firmware
ignores this command byte, so a host that does not know about it is unaffected.

Byte 2 is the first LED, byte 3 the count (1 to 20) in its low seven bits,
followed by count groups of red, green, blue. A count of 0 or over 20, or a
range that runs past the unit's last LED, is dropped. The count is checked
before the report length, so a count of 0 or 21 is a bad range rather than a
short report.

Bit 7 of byte 3 is the hold bit: the colours are kept and shown with the next
`80` that does not have it. Each LED shown takes the streamed colour as its
source; the other LEDs of its Light keep theirs. [per-led.md](per-led.md),
"`80` streamed colours", has the rules.

## Every LED its own: `82` to `85`

Additions of ours as well, and ignored by the vendor firmware
(`[vendor-behaviour]`): `82` asks or sets bus time and is answered with an
input report `82`, `83` defines a timeline, `84` gives LEDs a source, and `85`
commits what was staged. [per-led.md](per-led.md) is the contract: every byte,
every rule and the arithmetic. They have no target byte, like `80`. A host
never sends `80` to `85` to a unit that has not shown itself to be open
firmware (below).

In code they parse to `Command::BusTime`, `Command::Timeline`,
`Command::Source` and `Command::Commit`, and `bus_time_report` builds the
reply. A report that breaks a rule is dropped as `BadMode`, `BadSlot`,
`BadTimeline`, `BadSource` or `BadLedRange`.

## Accelerometer stream `81`

This one is an addition of ours; `[vendor-behaviour]` the vendor firmware
ignores this command byte, so a host that does not know about it is unaffected.
The command is for the Base only: to the Fader and Knob, `81` is an unknown
command whatever follows it.

Byte 2 is the mode. Mode `00` stops the stream. Mode `01` starts it, with the
rate in samples a second in bytes 3 and 4 (little-endian). Mode `02` asks for
one sample; while a stream is on it changes nothing (samples are already
arriving) and no separate report is sent. Bytes after those are not looked at.

The checks run in this order: on a unit other than the Base the command is
unknown; fewer than 3 bytes is too short; a mode other than 0, 1 or 2 is a bad
mode; mode 1 with fewer than 5 bytes is too short. The parser passes a rate of
0 on as it is. The samples come back in the input report described under
"Input: accelerometer samples". When the stream is sent and stopped is in
[core.md](core.md).

### How the stream behaves

For someone writing a host program:

- The stream is off at power-up.
- The rate: the Base runs the highest rate its sensor driver offers that is
  not above the rate asked for; if every rate it offers is above, the lowest.
  A wish of 0 therefore gives the lowest. The rate in every report is the one
  in use. It is the rate the Base asked its sensor driver for, a nominal
  figure and not a measured one, so a host that needs time should stamp
  reports as they arrive.
- A start (mode `01`) always starts afresh, also when a stream is already on:
  numbering restarts at 0 and samples not yet sent are dropped, including a
  single requested sample not yet sent.
- A stop (mode `00`) drops samples not yet sent and forgets a single-sample
  request not yet answered.
- The stream ends by itself when the host goes silent (no start-of-frame
  packets for 100 ms: a suspend, a sleeping computer, a pulled cable), and the
  host must ask again afterwards. The watch is described in
  [core.md](core.md).
- If the host reads too slowly, the Base keeps the newest 9 samples and drops
  the oldest. A host finds a loss by comparing a report's `first` with the
  previous report's `first` plus its count, computed modulo 65536: the
  difference is the number of samples lost.
- Two single-sample requests made before the first one's report has gone out
  give one report, carrying the sample taken after the later request.
- Reports already on their way, or buffered by the operating system, can still
  arrive after a stop or a restart, and after a restart at the same rate they
  look like new ones: a host that restarts should first read until nothing
  more arrives.
- A single-sample report has `first` 0 and `rate` 0; a stream report never has
  `rate` 0.

## The Roller

`[usb]` The Roller is USB product `0204`, "2xRoller, 4x1"; otherwise its
identity is the Knob's. Its HID report descriptor is the Knob's without feature
reports `32` and `34` (160 bytes). This was read from a host's cache of the
descriptors, 2026-12-11, and nothing was sent to the Module.

`[vendor-behaviour]` The vendor's Roller firmware has no Lighting: no Lights,
no LED driver, and no target code. It drops `2c`, `2d`, `2e`, `2f` and `30`
like any command it does not know, without reading the bytes after the
command. It handles the same service commands as the other three, which our
firmware refuses.

`[vendor-behaviour]` It answers GETs `2d`, `2e`, `2f`, `30`, `31` and `36` as
the Knob does, and gives the id and zeros for `32` to `35`.

`[usb]` One GET of `2e` was sent to one unit running the vendor firmware, on
2026-12-11: it answered `2e 0f 28 35 3e 25` and then the eleven characters
`01.00.03.01`, the Knob's shape. No other GET has been sent to a Roller.

What our firmware does for a Roller:

- It has no Lights, no LEDs and no target byte, so no report is addressed to
  it.
- A report shorter than 2 bytes is too short, and one whose first byte is not
  `02` is not an output report.
- The service commands `2a`, `2b`, `31`, `32`, `33`, `49` and `4a` are
  refused, as on the other units.
- Every other command byte is unknown, whatever follows it. That includes `2c`,
  `2d`, `2e`, `2f` and `30` (the Lighting commands, and the Effect speed), and
  our own `80` to `85`, which a Roller does not take. A report of two bytes,
  `02 81`, is unknown too, not too short.
- The GETs `2d`, `2e`, `2f`, `30`, `31` and `36` are answered as the Knob's
  are, from the same `State`. The GETs `32`, `33`, `34` and `35`, and any other
  id, get the id and zeros: with no Lights, `32` and `34` carry a count of 0.

### Input: turns

`[usb]` A turn is the input report `01 2a 04 00 01 02 d0 d1`, zero filled to
64 bytes. It was seen by listening. `d0` and `d1` are one byte for each roller:
`ff` means the roller did not move, and `00` or `01` means one step. The third
and fourth bytes are the payload length (4, little-endian), the fifth says
"roller turn", and the sixth is the number of rollers (2).

`[vendor-behaviour]` Each roller is a two-pin encoder. A report goes out for
every half cycle of it (one edge on each pin), and one report can carry a step
of both rollers.

`[vendor-app]` The Vendor app reads `01` as "down" and `00` as "up", and `d0`
as the right wheel and `d1` as the left.

`[usb]` Seen on one Roller on 2026-12-11, by listening while its owner pushed
one roller one way (nothing was sent to it): with the Roller lying across, its
contact end on the right, the second byte (`d1`) is the left roller, the one
at the end away from the contacts, and on it `00` is the roller's top pushed
up, away from a person sitting at the Roller's bottom edge.

It follows that the first byte (`d0`) is the right roller, at the contact end,
and, from `[vendor-behaviour]` (the direction rule is mirrored between the two
rollers), that `01` is down, the top pushed toward that person, on both. That
is also the `[vendor-app]` reading. The first byte and the down direction were
heard in an earlier listen whose strokes were not labelled, not in a
deliberate one.

`[usb]` In those listens one short stroke gave 11 to 24 reports, 12 to 80 ms
apart, and only one roller moved in any report: the steps are fine, much finer
than a click. How many half cycles one click is, if the rollers click at all,
is not known. The crate's names `Roll::Up` and `Roll::Down` are the Vendor
app's words, and `roller_report` builds this report from them.

## GET replies

Feature reports are read with a GET of the report id. Replies are 32 bytes,
zero filled. Byte 0 is the id.

`[vendor-behaviour]` The vendor firmware answers GETs of `2d` to `36` in the
layouts below, and this firmware answers each one in the same layout. The
Base, Fader and Knob share one layout for each id, except that `33` has
content only on the Fader and `35` only on the Base. The Roller shares the
layout of the replies it has: see "The Roller" above.

`[usb]` One real Base, one Fader and one Knob were recorded: each answered a
GET of every id from `2d` to `36` with 32 bytes, and no GET failed. Their
replies were checked against the layouts for each unit: `get_reply`, given the
values from each recording, gives back all ten replies byte for byte, apart
from the version string in `2e`, which is ours on purpose. Where the text below
says more than a recording shows (for example how `31` is built, or what the
five bytes of `33` mean), that part keeps its `[vendor-behaviour]` or
`[vendor-app]` tag. `[usb]` The HID report descriptors list `33` for the Fader
only and `35` for the Base only.

`[vendor-app]` Cooler Master's app reads `31` when it connects, then `2e` for
the version. It reads the Base's orientation from the tilt input report and
can read it from `35`.

| Id | What | Layout after the id |
| --- | --- | --- |
| `2d` | The loader | `0f`, 4 checksum bytes, 11 version bytes. |
| `2e` | The running application | `0f`, 4 checksum bytes, 11 version bytes. Ours is `90.00.01.00`. |
| `2f` | The backup copy of the application | `0f`, 4 checksum bytes, 11 version bytes. |
| `30` | The serial | The serial length, then the serial (at most 29 bytes). |
| `31` | Device info | One byte, then zeros. |
| `32` | Brightness | The number of Lights, then one level (0 to 100) per Light. |
| `33` | Fader positions, Fader only | `05`, then five positions. |
| `34` | The current Effect of each Light | The number of Lights, then one Effect number (0 to 9) per Light. |
| `35` | Orientation, Base only | `00`, then the tilt state. |
| `36` | Config info | `10`, then 16 bytes. |

The number of Lights is 1 on the Base, 5 on the Fader and 3 on the Knob; the
Roller has none.
Version strings are 11 ASCII bytes and a shorter one is padded with zeros.

- `2d`, `2e`, `2f`: `0f` is the length of what follows (4 + 11). The three
  replies have one layout. `[usb]` The recorded Base, Fader and Knob each
  answer all three in this layout, and on each unit the reply for the backup
  copy carried the same checksum and version as the application's.
  `[vendor-behaviour]` `2d` describes the vendor loader and `2f` the backup
  image, both kept in flash. Under this firmware they stay there untouched (a
  rule of this project), so the truthful reply describes what is stored, not
  something this firmware makes up. The crate cannot read flash: the caller
  supplies a checksum and a version for each (`State::loader`,
  `State::backup`). `[vendor-behaviour]` The checksum of the running
  application is the CRC32 of its image; ours is supplied by the caller
  (`State::crc`).
- `30`: the length byte is the serial's length, and the serial follows.
  `[usb]` The recorded Base, Fader and Knob answer this layout, and all three
  serials are 20 characters long. This firmware cuts a serial to 29 bytes.
  `[usb]` On all three recorded units the length byte is the same number that
  `31` carries (see below).
- `31`: `[usb]` on the recorded Base, Fader and Knob the byte is at offset 1
  and is 20 on all three, and the rest is zero, offset 2 included. All three
  serials are also 20 characters long, so the recordings cannot tell "always
  20" from "the serial's length". `[vendor-behaviour]` The vendor firmware
  builds it from the same stored number as the serial's length, on all three
  units. The meaning is not known. `[vendor-app]` The app's interface
  notes say the byte is at offset 2 and do not say what it means; the recorded
  replies have offset 2 at zero, so the app sees 0 there on a real unit and on
  this firmware alike. The caller supplies the byte (`State::device_info`). It
  defaults to 20 (`DEVICE_INFO_DEFAULT`): that is the value recorded on a Base,
  a Fader and a Knob, all three with 20-character serials.
- `32`: `[usb]` the recorded Base answers a count of 1 and one level, the
  Fader a count of 5 and five levels, the Knob a count of 3 and three. Levels
  over 100 read as 100. A missing level reads as 0.
- `33`: `[usb]` the recorded Fader answers `05` and then five bytes, and the
  rest of the reply is zero. The five bytes were zero too, with all five
  faders at the bottom of their travel, so the recording shows the `05`,
  that five bytes follow, and that a fader at the bottom reads 0. It does
  not show the top of the range. `[vendor-behaviour]` Only the Fader has
  Fader positions.
  `[vendor-app]` The app uses each as 0 to 100. That range is not otherwise
  confirmed, so this firmware passes each byte on as the caller gives it
  (`State::fader_positions`; a missing one reads as 0). `[usb]` The recorded
  Base and Knob answered the id and zeros.
- `34`: `[usb]` the recorded Base answers a count of 1 and one Effect number,
  the Fader a count of 5 and five, the Knob a count of 3 and three.
  `[vendor-behaviour]` The vendor firmware answers one Effect per Light from
  its stored Lighting state. Ours answers the Effect each Light has now,
  supplied by the caller (`State::effects`). A missing one reads as off.
  Nothing is saved in stage 1, so after power-up it is the Effect the
  firmware starts with.
- `35`: `[vendor-behaviour]` the byte at offset 1 is `00` and the tilt state
  is at offset 2. It is the same byte the tilt input report carries, with the
  same values: 1 for horizontal, 0 for vertical (see "Input: tilt" below).
  `[usb]` The recorded Base answered all zeros. That fits a state byte of 0,
  which `[vendor-behaviour]` is what the byte holds from power-up until the
  first decision, but the recording alone does not show where the tilt state
  sits. `[vendor-app]` The app reads a tilt state of 1 as horizontal and
  anything else as vertical. `[usb]` The recorded Fader and Knob answered the
  id and zeros, and the descriptors do not list `35` for them.
- `36`: `[usb]` the recorded Base, Fader and Knob each answer `10` and 16
  bytes. `10` is the length (16) and is always sent. `[usb]` On all three
  units the 16 bytes are one 8-byte group sent twice, and the last three bytes
  of the group are zero; the group differs from unit to unit. On the three
  recorded units the two halves are equal, so read as the four groups of 4
  below, the third equals the first and the fourth the second.
  `[vendor-behaviour]` The 16 bytes are four groups of 4: two come from the
  config block in flash and two from the factory block, read only. Their
  meaning is not known. The caller supplies the bytes (`State::config`); fewer
  than 16 are padded with zeros, more are cut.

Any other id gets the id, then zeros. That is final, not a placeholder:
`[vendor-behaviour]` the vendor firmware does the same for an id outside `2d`
to `36`, and for `33` on the Base and Knob and `35` on the Fader and Knob.

Bytes whose meaning is not known (all of them are supplied by the caller and
carried through in place): the device info byte in `31`, and every byte of the
config info in `36`.

In code, `get_reply(unit, id, &state)` takes one `State` that the caller
keeps current. It never panics: slices are cut to the room the reply has.

## USB identity

`[usb]` Every unit has vendor id `2516` and the manufacturer string
`COOLER MASTER`. The product ids and strings are:

| Unit   | Product id | Product string  |
| ------ | ---------- | --------------- |
| Base   | `01f6`     | `Base, 4x6`     |
| Fader  | `0200`     | `5xFader, 4x2`  |
| Knob   | `0202`     | `3xKnob, 2x2`   |
| Roller | `0204`     | `2xRoller, 4x1` |

`[usb]` Each unit is a full-speed device with one HID interface (class `03`, no
subclass, no protocol) and two interrupt endpoints of 64 bytes polled every
3 ms: `81` in and `02` out. It declares a maximum power of 100 mA.

`[usb]` The descriptors the kernel holds for one Base, one Fader and one Knob
say the same on all three:

- Device: USB version 1.10; device class, subclass and protocol 0; a control
  endpoint packet size of 8 bytes; device version (`bcdDevice`) 0.00; string
  indices 1 for the manufacturer, 2 for the product and 3 for the serial
  number; one configuration.
- Configuration: one interface; attributes `80` (bus powered, no remote
  wakeup); 100 mA.
- Interface 0: HID (class 3), subclass 0, protocol 0, two endpoints.
- HID descriptor: HID version 1.10, country code 0, one report descriptor.
- The serial-number string is the unit's serial: the same text GET `30`
  carries.

A firmware must report the unit's own serial as its serial-number string,
because hosts may tell units apart by it. `crates/mh-protocol/src/usb.rs`
has the values above as constants, except the serial and the fields every
plain HID device has (the classes and the counts), which its module comment
lists.

`[usb]` Each unit's HID report descriptor is one application collection (usage
page `0c`, usage `01`) with one entry per report. Every entry is a vendor usage
(`ff00`) of byte values from 0 to 255, in this order: the output report `02`
and the input report `01` (63 data bytes each), then the feature reports (31
data bytes each, 32 with the report id):

| Unit   | Feature reports                      | Descriptor |
| ------ | ------------------------------------ | ---------- |
| Base   | `03`, `2d` to `32`, `34`, `35`, `36` | 211 bytes  |
| Fader  | `03`, `2d` to `34`, `36`             | 211 bytes  |
| Knob   | `03`, `2d` to `32`, `34`, `36`       | 194 bytes  |
| Roller | `03`, `2d` to `31`, `36`             | 160 bytes  |

So the descriptors declare `33` for the Fader alone and `35` for the Base
alone, and the Knob declares neither. The Roller also leaves out `32` and `34`,
for it has no Lights. That is what a host sees in the
descriptor, not a list of the GETs a unit answers: a GET of an id a unit does
not declare is still answered, with the id and zeros (see "GET replies"). The
descriptors also declare a feature report `03`. It is not one of the GET ids
described above, and this firmware answers it like any other id outside `2d` to
`36`: the id, then zeros.

`crates/mh-protocol/src/usb.rs` builds each descriptor from these lists. The
file the kernel keeps for each hidraw node
(`/sys/class/hidraw/*/device/report_descriptor`) can be compared with it
without sending anything to a unit.

This identity is the vendor's on purpose, so that hosts written for the vendor
firmware find the unit. The device version (0.00, above) does not tell the
firmwares apart; the version string (see below) does.

## Telling open firmware apart

The version string is `90.00.01.00`. A first digit of 9 marks open firmware, so
a host reads the version with a GET of `2e` and treats a version that starts
with `9` as open firmware.

A lit unit on open firmware then says which version of the per-LED contract it
keeps, and how many timeline slots and keyframes it has, in its reply to `82`
([per-led.md](per-led.md), "`82` bus time (input)").

## Input: tilt

`[vendor-behaviour]` An input report is `01`, then a byte that says what it
carries, then the length of its payload in bytes 2 and 3 (little-endian), then
the payload from byte 4. The tilt report is `01 2b 01 00 <state> 00 ...`, zero
filled to 64 bytes: its payload is one byte, the tilt state, in byte 4.

`[vendor-behaviour]` The state byte is 1 for horizontal and 0 for vertical. 0
is also what it holds from power-up until the first decision. The vendor
firmware uses a third value, 2, right after an orientation calibration (`2f` on
the Base) until the next decision. This firmware refuses that command (see
"Refused commands") and never sends 2. GET `35` carries the same byte.

Horizontal and vertical are taken to be the two ways round the Base can stand,
not "lying down" and "upright". That is an inference; why, and which axis of
the sensor goes with which, is in [base.md](hardware/base.md), "The tilt
sensor". `[vendor-app]` The app reads 1 as horizontal. Which pose it draws for
each state has not been watched on a real Base yet.

`[vendor-behaviour]` The vendor firmware sends the tilt report about twice a
second while it has a decision, whether or not the state changed, and only
while the host is there. It sends nothing at start-up and nothing on a host
request.

## Input: accelerometer samples

This report is an addition of ours, sent after an `81` request (see
"Accelerometer stream `81`"). It uses the same frame as the tilt report: `01`,
the byte `81`, then the payload length in bytes 2 and 3 (little-endian). The
payload length is `5 + 6 * n` for `n` samples.

| Bytes | Holds |
| --- | --- |
| 0 | `01`, the input report id |
| 1 | `81` |
| 2-3 | the payload length, `5 + 6 * n`, little-endian |
| 4-5 | `first`, little-endian |
| 6-7 | `rate`, little-endian |
| 8 | `n`, the number of samples: the firmware sends 1 to 9, never 0 |
| 9 onward | `n` samples of 6 bytes each |
| the rest | zero, up to 64 bytes |

A sample is x, y and z, each a signed 16-bit count, little-endian. A count is
1/1024 g: an axis pointing straight along gravity reads about 1024 (the sample
scale is in [base.md](hardware/base.md), "The tilt sensor"). With 9 samples,
the most one report holds, the last byte used is index 62. Given more than 9
samples the builder leaves the rest out.

`first` is the number of the first sample in the report, counted from the start
of the stream, and it wraps at 65536. `rate` is the stream's rate in samples a
second. A report for a single requested sample, outside a stream, has `first`
0 and `rate` 0. When the stream is sent and stopped is in [core.md](core.md).

`[vendor-behaviour]` The vendor firmware has no accelerometer stream; the only
thing it tells a host from the tilt sensor is the tilt state (see "Input:
tilt").
