# The core: the Base's and the Roller's behaviour without the chip

For whoever writes the firmware binary. The `mh-core` crate holds what the
Base and the Roller do, as plain functions of the time and the bytes it is
handed, so a PC can test all of it. It is `no_std`, allocates nothing and
touches no hardware.
This page says what it is, which calls a binary makes and when, and what is
still missing. Terms (Light, Effect, Lighting) are those of
[lighting.md](lighting.md). Tags follow [provenance.md](provenance.md); this
page repeats no vendor fact, it links to the pages that carry them.

## What it is and is not

It is:

- `Device`, one Base: 22 LEDs in one Light (`Device::base`). It takes output
  reports, answers feature GETs, hands out input reports and says what to do
  with the LED strip.
- `Tilt`, which decides which way round the Base stands from the tilt
  sensor's samples.
- `AccelStream`, the queue of accelerometer samples a host asks for with the
  `81` command (it is inside `Device`; a binary calls it through `Device`).
- `UsbWatch`, which notices when the host has gone silent (it is inside
  `Device` and `RollerDevice`; a binary does not call it).
- `RollerDevice`, one Roller (see "The Roller" below), with `Quadrature`
  and `Rollers` inside it, which turn the levels of the encoders' pins into
  turn reports.

It is not a firmware. It reads no clock, sets up no USB, SPI or I2C, reads no
flash and has no main loop. It does not know whether the USB bus is
configured: the only things it learns about the host are the start-of-frame
packets with their frame numbers (`sof`) and a bus reset (`bus_reset`).
Everything it needs arrives as an argument and everything it
decides leaves as a return value. The reports and their replies are in
[protocol.md](protocol.md), the Effects and the wire format in
[lighting.md](lighting.md), the board in [hardware/base.md](hardware/base.md).

## The calls a binary makes

Time is a wrapping millisecond counter (`u32`) the binary keeps; every call
that needs it takes it as `now_ms`.

| When | Call | What comes back |
| --- | --- | --- |
| Start-up | `Device::base(identity)` | The Base. `Identity` is what the unit cannot change and the binary reads from flash: loader and backup image (checksum and version), the checksum of the running image, the serial, the device info byte and the config bytes. |
| Start-up, after `base` | `with_accel_rates(&rates)` | The same Base, now knowing the sample rates the sensor driver can run, in samples a second, in any order (zeros are ignored). Without it the Base does not know the `81` command. |
| A start-of-frame packet | `sof(now_ms, frame)`, `frame` being the chip's frame number register as it reads then (`USBD_FN`; the low 11 bits are looked at) | Nothing. |
| A USB bus reset | `bus_reset()` | Nothing. Bus time counts as not set from here on ([per-led.md](per-led.md), "Bus time"). |
| An output report | `output_report(&bytes)` | `Ok(Applied::Lighting)`, `Ok(Applied::Refused(cmd))` for a recognised vendor service command that is not carried out, `Ok(Applied::Accel)` for an `81` that changed the accelerometer stream, `Ok(Applied::BusTime)` for an `82`, whose reply then waits in `input_report`, or `Err(Ignored)`. Never panics, whatever the bytes. |
| A feature GET of id `id` | `feature(id)` | The 32-byte reply to send. |
| A tilt sensor sample, its six data bytes `raw` | `Tilt::sample(now_ms, decode_sample(raw))` | `Some(orientation)` when the settled orientation changes, else `None`. Pass a `Some` on to `Device::set_orientation`. |
| Every new accelerometer sample the binary reads, always | `accel_sample([x, y, z])`, the output of `decode_sample`, the same `[x, y, z]` handed to `Tilt::sample` (1024 counts per g) | Nothing. The core decides whether the sample is wanted: it ignores it when no stream is on. Hand each sample in exactly once, on the sensor's new-data signal, never the same reading twice: a repeat would be numbered as a new sample. |
| After an output report, and in the main loop | `accel_rate()` | `Some(rate)` while a stream is on: set the sensor to that rate. `None`: set it to the rate the binary uses for tilt. |
| Every millisecond or so, in the main loop | `poll(now_ms, &mut frame)` | `Leds::Draw`, `Leds::Black` or `Leds::Hold`. |
| After `poll` says `Draw` or `Black` | `mh_lighting::encode(&frame, &mut bytes)` | The number of bytes to send to the strip: `wire_len(22)`, 529. |
| When the interrupt IN endpoint is free | `input_report()` | `Some(report)` to send, or `None`. |

What to do with each answer of `poll`:

- `Draw`: `frame` holds the next frame; encode it and send it.
- `Black`: `frame` is all dark; encode it and send it, once. No more are
  asked for until the host is back. The strip keeps showing black.
- `Hold`: do nothing. The strip keeps what it shows and `frame` is not
  touched.

A `Black` can follow a `Draw` by one poll, and a `Draw` can follow a `Black`
by one poll, while a frame takes time to send (the figure for the Base is
under "The LED strip" in [hardware/base.md](hardware/base.md)). So the binary
queues a frame behind one still going out, never drops a `Black`, and keeps
the line low between frames as base.md describes.

`poll` also does the timing. While the host is there it asks for a `Draw` at
every bus time divisible by `FRAME_MS` (20 ms), and for one at once when the
host arrives and after a host has set bus time. The time given to everything
drawn is the frame's bus time, not `now_ms`, so two units on one host draw the
same thing at the same moment. Bus time comes from the frame numbers handed to
`sof`; between packets `poll` carries it on with `now_ms`, so a frame is drawn
on time when a packet is lost. Before a frame is drawn, a commit whose time
has come is carried out ([per-led.md](per-led.md), "`85` commit"). It
queues the tilt report much the same way: at once when the host arrives, then every
`TILT_REPEAT_MS` (500 ms), once an orientation is known. When the host has
sent no packet for `USB_SILENCE_MS` (100 ms) it asks for one `Black` and then
`Hold` until a packet comes. At power-up, before any host, it asks for one
`Black` too.

### Two rules for the binary

1. **Start-of-frame packets arrive in the USB interrupt and everything else
   runs in the main loop, and every `Device` method but `feature` and
   `accel_rate` takes `&mut self`.** Those two take `&self`, but they read
   state the others write, so they count as ones of the others. `accel_sample`
   and `accel_rate` belong with the main-loop calls. `sof` is called once per
   packet and never with a time already handed in; `bus_reset` belongs with
   it. The binary has to keep the interrupt
   and the main loop apart, in one of two ways:
   - A critical section around the `Device` every time either side touches
     it, the interrupt calling `sof` itself. `UsbWatch` accepts a packet
     stamped a moment ahead of the `now_ms` of the poll that follows, so a
     time read just before the poll is fine.
   - The interrupt only stores the time of the packet and the frame number
     it read, and sets a flag. The main loop, with interrupts off for those
     reads, takes the time and the frame number and clears the flag, and calls
     `sof` with them only when the flag was set. The chip's core (Cortex-M0, ARMv6-M) has no atomic swap, which is
     why the two reads go under interrupts off.

   The silent-host check also ignores a stamp it has already declared silent,
   so a stale time handed in again does not bring the host back. That is a second line
   of defence, not a licence to call `sof` without a new packet.

   On order, in the main loop: take the start-of-frame flag and call `sof`
   before `poll`, and handle output reports after that. A start command
   handled while the core still sees the link as Down (right after a resume)
   is undone by the next `poll`.
2. **`input_report` does not look at whether the host is there.** It hands out
   a report once. The binary calls it only when the interrupt IN endpoint is
   free to take one, and sends what it gets at once. A reply to an `82` goes
   first and is built as it is taken, with bus time as it is then, so the less
   time passes between taking it and the host collecting it, the better the
   host knows the unit's bus time; one taken and not sent is lost, and the
   host's check fails. A tilt report taken and
   not sent is lost until the next repeat. A stream report taken and not sent
   is lost for good: the host sees the gap in the numbering. While the host is away `poll` queues
   no repeats, but a change of orientation (`set_orientation`) still queues
   one report whatever the link, and `input_report` will return it.

### What a binary needs to know

- Dependencies: `mh-core`, and also `mh-protocol` and `mh-lighting`, for the
  types the calls use (`Rgb`, `Image`, `Ignored`, the length constants,
  `encode`).
- The USB identity: the binary takes the whole of it from `mh_protocol::usb`
  (ids, strings, descriptor fields, endpoints and the HID report
  descriptor), and the serial-number string from the unit's flash: the same
  bytes it hands to `Identity::serial`, so the string and GET `30` agree.
  See "USB identity" in [protocol.md](protocol.md).
- Sizes: output and input reports are 64 bytes (`REPORT_LEN`), feature replies
  32 (`FEATURE_LEN`). A Base frame is `[Rgb; 22]`; sent to the strip it is 529
  SPI bytes.
- `encode` needs a buffer of at least `wire_len(22)` bytes; with a shorter one
  it writes nothing and returns 0.
- Start the tilt rule with `Tilt::new(TiltConfig::DEFAULT)`. Its thresholds
  are a first guess, to be tuned on a real Base.
- `Tilt::sample` takes samples in sensor counts, 1024 per g at the range
  "The tilt sensor" in [hardware/base.md](hardware/base.md) gives. Turn the
  six data bytes read from the sensor into one with `decode_sample`, which
  takes each axis's 12-bit value out of its byte pair; read as plain 16-bit
  numbers, the samples would be 16 times too large. `decode_sample` ignores
  the new-data bits; what to do with them is the binary's choice.
- Taking a report between `set_orientation` and the next `poll` can give two
  identical tilt reports one poll apart (the `poll` queues its own). It is
  harmless.

### The accelerometer stream

A host asks for samples with the `81` command (see "Accelerometer stream
`81`" in [protocol.md](protocol.md)); the samples come back as input reports
(see "Input: accelerometer samples" there). The binary hands every sample it
reads to `accel_sample` and the core does the rest.

- A Base whose binary listed no rate above zero does not know the command:
  `output_report` answers `Err(Ignored::Unknown(0x81))` for a well-formed
  `81` (modes 0 to 2). A malformed one is dropped by the parser with its own
  reason (`TooShort` or `BadMode`), as on any Base.
- Mode 1 starts the stream. The core runs it at the highest listed rate not
  above the one asked for, or at the lowest listed rate when every one is
  above it. `accel_rate` then returns that rate. A start always begins afresh,
  also when a stream is already on, at the same rate or another: the waiting
  samples are dropped and the next sample is number 0.
- Mode 0 stops the stream, drops the waiting samples and forgets a waiting
  single-sample request (mode 2 with no sample yet). So does a new start, and
  so does a silent host (below).
- Mode 2 asks for one sample. While a stream is on it changes nothing, for
  samples are flowing. Otherwise the next sample handed in is queued alone and
  its report has `first` 0 and `rate` 0; the sample after it is ignored, and
  `accel_rate` stays `None`.
- While a stream is on, each sample handed in is numbered, counting from 0 and
  wrapping at 65536, and queued. A report holds every waiting sample, up to 9,
  oldest first, and `input_report` takes them all at once. If 9 already wait
  when another comes, the oldest is dropped. A host sees the loss as a jump in
  `first`. A host finds how many were lost as protocol.md describes under
  "How the stream behaves": the report's `first` minus the sum of the previous
  report's `first` and its count, modulo 65536.
- With no stream on and no single sample waiting, samples are ignored.
- A waiting tilt report goes out before a stream report. The tilt repeat, the
  frames and every feature reply are the same with or without a stream.
- The stream ends when the host goes silent: the first `poll` that finds the
  link Down stops it, drops the waiting samples and makes `accel_rate` `None`.
  When the host returns it has to ask again.

### What the replies hold

GET `34` carries the Effect each Light was last given, also when some or all
of its LEDs are on a stream or a timeline: no report of
[per-led.md](per-led.md) changes a Light's Effect, and the LEDs still on it
go on showing it. GET `32` carries the
brightness. GET `35` carries the same orientation byte as the tilt report
(see "Input: tilt" in [protocol.md](protocol.md)); it changes when
`set_orientation` is given a new orientation.

## The Roller

`RollerDevice` is one Roller: two rollers, each an encoder with two pins, no
Lighting and no LEDs. The pins are in [hardware/roller.md](hardware/roller.md),
the reports in [protocol.md](protocol.md). A Roller binary makes these calls,
with the same wrapping millisecond counter as the Base:

| When | Call | What comes back |
| --- | --- | --- |
| Start-up | `RollerDevice::new(identity)` | The Roller. `Identity` is as for the Base. |
| Start-up, after `new`, before the first edge | `pins(r, a, b)` once for each roller `r`, with the levels as they are | Nothing. Without it the first edge after power-up is only remembered and the first half cycle is lost. |
| A start-of-frame packet | `sof(now_ms)` | Nothing. |
| On every edge interrupt of either pin of a roller | `pins(roller, a, b)`, the present levels of the roller's two pins, `roller` 0 or 1, pin A the first pin of each pair in [hardware/roller.md](hardware/roller.md) | Nothing. A `roller` that does not exist is ignored. Repeats with unchanged levels are harmless, but **the pins must be looked at at least once between any two edges of the pair**: a look that misses one edge loses that half cycle, and a look that misses two reads the turn backwards. A timer is therefore only safe if it is faster than the fastest edges the roller can make; edge interrupts are the safe choice. |
| Often, in the main loop | `poll(now_ms)` | Nothing. |
| When the interrupt IN endpoint is free | `input_report()` | `Some(report)` to send, or `None`. Each report is handed out once. |
| An output report | `output_report(&bytes)` | `Ok(Applied::Refused(cmd))` for a recognised vendor service command, which is not carried out, or `Err(Ignored)`. Never panics. |
| A feature GET of id `id` | `feature(id)` | The 32-byte reply to send. |

`pins` may be called from the pin interrupt. Every other call on the
`RollerDevice`, made from the main loop or from an interrupt of another
priority (`sof`), must then run with the pin interrupt masked, so that `pins`
never runs in the middle of one: the first way "Two rules for the binary"
above offers for `sof`, a critical section. The second way there, storing a
value and setting a flag for the main loop, does not carry over to `pins`:
handing the pin levels to the main loop later is a slow timer, with the
losses the `pins` row describes.

How a half cycle is counted: the decoder counts a quarter step at each change
of one pin, +1 when pin A is leading and -1 when pin B is leading (the cycle
00, 10, 11, 01, 00, written `ab`, is +1 at every change). A half cycle counts
when the pins have gone from one equal state (00 or 11) to the other; out and
back counts nothing; a start with the pins unequal counts nothing until an
equal state has been reached. A change of both pins at once means an edge was
missed, and counts nothing.

One half cycle is one step. On roller 0 a step is `Down` when pin A led and
`Up` when pin B led; roller 1 is the other way round. Steps wait, up to 32
(`ROLL_BACKLOG`) each way for each roller, and each `input_report` takes one
step off each roller that has one waiting. Steps one way cancel against steps
the other way. A step past 32 is dropped, and so are all waiting steps while
the host is silent: `poll` clears them as long as the link is Down, so a turn
nobody was there to see is never replayed.

The host can also be there with no program listening: the link is Up, but
nothing collects the interrupt IN endpoint. Steps that wait with no report
taken for 100 ms (`ROLL_STALE_MS`) are dropped by `poll`, so a turn made while
no program was listening is not replayed when one opens the device later. The
100 ms is counted from the first `poll` that finds steps waiting, and every
report taken starts it again for the steps still waiting, so a host that
collects at least every 99 ms loses nothing. The core cannot take back a
report it has already handed out: one that was handed to the endpoint just
before the host stopped collecting can still be collected late. Whether the
binary withdraws an uncollected report from the endpoint is the binary's
decision, to be made when the Roller binary is written. `pins` carries no
time and never drops a step for age; only `poll` and `input_report` know the
time.

## What differs from the vendor firmware

All of these are our decisions, made on purpose.

- At power-up the Lighting is Rainbow at brightness 100 and speed 50, with the
  colour white, because nothing is saved yet. The save flags in `2c` and `2d`
  are accepted and ignored.
- Frames are drawn every 20 ms, 50 a second, while the host is there, at the
  bus times divisible by 20, and the Effects are drawn on bus time, so units
  on one host are in step.
- Single LEDs can be given a colour or a timeline of their own, and several
  units made to change at one instant: [per-led.md](per-led.md). All of it is
  ours.
- The tilt rule is our own. The rule is in the doc comment of `Tilt` and its
  numbers (`TiltConfig::DEFAULT`) are a first guess, to be tuned on a real
  Base. It accepts the Base either way up (the two orientations are described
  in "The tilt sensor" in [hardware/base.md](hardware/base.md)), and a Base
  lying flat reads as neither, so the last orientation stays.
- The calibration command is refused (see "Refused commands" in
  [protocol.md](protocol.md)), so the tilt state byte only ever takes the two
  values described under "Input: tilt" there.
- The tilt report also goes out at once when the orientation changes and at
  once when the host returns, on top of the repeat every `TILT_REPEAT_MS`.
  What the vendor firmware sends is under "Input: tilt" in
  [protocol.md](protocol.md).
- Until the first decision, GET `35` answers 0 and no tilt report is sent. A
  Base lying flat at power-up never decides, so that can last as long as it
  lies flat. [protocol.md](protocol.md) says what a host reads 0 as (`35`
  under "GET replies").
- The Effects and the drive limit are ours: [lighting.md](lighting.md)
  describes them, and its section "The drive limit" compares the limit with
  the vendor firmware's.
- The accelerometer stream is ours; what the vendor firmware sends from the
  sensor is in [protocol.md](protocol.md), "Input: accelerometer samples".
- One black frame is sent at power-up, before the host is there, so the strip
  starts dark.
- The Roller has no 3 ms hold-off after an edge, so a fast spin reports its
  steps instead of none. Steps are kept while a report waits to be collected
  instead of being lost, but only for 100 ms (`ROLL_STALE_MS`): steps that
  nobody collects in that time are dropped, so a turn made while no program
  had the device open is not replayed later. The vendor firmware replays at
  most one report in that case; ours can also deliver one report late, the one
  already handed to the endpoint when the host stopped collecting. Out and
  back, and chatter on a pin, give no report.
  Reports start as soon as the host is there, without waiting for Set Idle.
  The report bytes and the pace of one report per half cycle are the
  vendor's. The vendor side of each of these is recorded in two places: the
  vendor decoder's limits in [hardware/roller.md](hardware/roller.md)
  (`[vendor-behaviour]`), under "The rollers", and the report's bytes and
  pace in [protocol.md](protocol.md), under "Input: turns".

## What is not in it yet

- The watchdog: the core never feeds one.
- Drivers: USB (the endpoints, descriptors and enumeration), the SPI that
  drives the strip, the I2C that reads the tilt sensor, the clock and the
  pins. `m032-pac` has the chip's registers; nothing uses them yet.
- Settings: nothing is saved to flash, so the Lighting always starts as above.
- The Roller's pin and interrupt driver, and whether one step should span
  more than one half cycle, which is for when the encoder's clicks have been
  counted on the device.
- The Fader's and the Knob's Controls (the Fader's positions, the Knob's
  input) and the Fader's and Knob's own Lighting. `Device` is the Base only;
  GET `33` is not built from live positions. The parser and `Lighting` take
  the Fader's 40 LEDs in five Lights and the Knob's 9 in three already, the
  reports of [per-led.md](per-led.md) included.
- The driver's side of bus time: reading the frame number register in the
  start-of-frame interrupt and telling the core of a bus reset. The register
  is in `m032-pac`; nothing reads it yet.
- The accelerometer stream's rate list, the sensor driver that reads samples
  at those rates and the highest rate the sensor and the link can carry wait
  for hardware: `with_accel_rates` is given a list, and the core has no
  figure of its own.
- The cost of `poll` on the chip has not been measured. A Rainbow frame does
  several divisions per LED, an LED on a timeline a few more, and the drive
  limit more when it bites. A commit copies the staged timelines and sources
  over the live ones, about a kilobyte, inside `poll` or `output_report`. It is to
  be timed on a development board with the same chip before the critical
  section of rule 1 is designed around it.

## Tested

`crates/mh-core/tests/session.rs` plays one whole host session through the
calls above: power-up, the host arriving and reading the unit, the tilt
settling, Lighting set over USB, direct control of LEDs, thirty seconds of
Rainbow, the host going silent and coming back. A second test there plays a
host reading the Base's accelerometer, one sample and then a stream, through
the cable coming out and going back in.

`crates/mh-core/tests/per_led.rs` covers bus time over USB, the frames drawn
on it and the commit, one rule of [per-led.md](per-led.md) a test.
`crates/mh-core/tests/host_session.rs` plays the Base a session recorded on
the host's side and holds it to the same replies and the same frames (see
"Test vectors" in per-led.md).
