# The Base

What the Base's board needs from its firmware, as far as it is known. Tags
follow [provenance.md](../provenance.md): `[vendor-behaviour]` was read from
what the vendor firmware does, `[usb]` was seen over USB, `[board]` was
measured on the board. Little has been measured on the board yet: a
`[board]` cell is empty until its fact has been.

Lines that come from Nuvoton's manual cite it the way [m032.md](m032.md) does
("TRM" is the M031/M032 Technical Reference Manual, Rev 2.03). In a table the
citation has its own Manual column, and the Tag column holds only tags. A row
with a citation and no tag comes from the manual alone: the tags name ways of
learning about the Base, and reading the manual is not one of them. Pin
numbers are for the LQFP48 package (TRM §4.1.4, Table 4.1-29, pp. 130-132).
The manual lists which functions a pin offers but not the codes that select
them; those codes come from Nuvoton's `StdDriver/inc/sys.h` in the device pack
named in m032.md.

## The chip

| Fact | Tag | Manual | `[board]` |
| --- | --- | --- | --- |
| The Base's firmware image carries the identity string `CoolerMaster M0064 M032LE`, which names Nuvoton's M032LE | `[vendor-behaviour]` | | |
| The only M032LE part in Nuvoton's selection guide is the M032LE3AE, the chip [m032.md](m032.md) describes: 128 KB flash, 16 KB SRAM, at most 48 MHz | | TRM §3.2.6, p. 39 | |
| The marking on the chip (not read yet) | | | |

## Pins

| Pin | Name | Function | Connects to | Tag | Manual | `[board]` |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | PB.5 | I2C0_SCL | tilt sensor, clock | `[vendor-behaviour]` | | |
| 2 | PB.4 | I2C0_SDA | tilt sensor, data | `[vendor-behaviour]` | | |
| 3 | PB.3 | GPIO input, interrupt on a falling edge, de-bounced | tilt sensor's interrupt output (inferred, see below) | `[vendor-behaviour]` | | |
| 8 | PA.10 | USCI0_DAT0 (SPI data out); first set up as a GPIO output driven low | LED strip data input | `[vendor-behaviour]` | | |
| 13, 14 | PF.3, PF.2 | not set up: the crystal (XT1) function is unused | unknown | `[vendor-behaviour]` | | |
| 17 | PA.5 | UART0_TXD, 115 200 baud, 8 data bits, no parity, 1 stop bit | text log output; where it goes is unknown | `[vendor-behaviour]` | | |
| 18 | PA.4 | UART0_RXD, set up but never read | unknown | `[vendor-behaviour]` | | |
| 24 | nRESET | reset input, active low | the debug header | | TRM §4.3, p. 173 | `SWD1` hole 4, by continuity |
| 25 | PF.0 | ICE_DAT, never changed from its reset function | the debug header | `[vendor-behaviour]` | | `SWD1` hole 2, by continuity |
| 26 | PF.1 | ICE_CLK, never changed from its reset function | the debug header | `[vendor-behaviour]` | | `SWD1` hole 3, by continuity |
| 33 | USB_VBUS | VBUS detection, used | USB upstream | `[vendor-behaviour]` | | |
| 34 | USB_D- | USB data | USB upstream | | TRM §4.3, p. 175 | |
| 35 | USB_D+ | USB data, with the chip's own pull-up | USB upstream | `[vendor-behaviour]` | | |
| 36 | USB_VDD33_CAP | USB regulator decoupling | capacitor | | TRM §4.3, p. 175 | |
| all others | | not set up: left at their reset state | unknown | `[vendor-behaviour]` | | |

- `[vendor-behaviour]` The vendor firmware changes exactly three pin-function
  registers, each by a read-modify-write of single fields: in `SYS_GPB_MFPL`,
  PB4MFP and PB5MFP to 6 (I2C0_SDA, I2C0_SCL); in `SYS_GPA_MFPL`, PA4MFP and
  PA5MFP to 8 (UART0_RXD, UART0_TXD); in `SYS_GPA_MFPH`, PA10MFP to 6
  (USCI0_DAT0). It writes no other pin-function register, ever.
- `[vendor-behaviour]` The only other pin settings it makes are PB.3 as an
  input with a falling-edge interrupt and de-bounce, and PA.10 as a push-pull
  output with its output latch at 0 (`Px_MODE`, `Px_INTTYPE`, `Px_INTEN`,
  `Px_DBEN`, `GPIO_DBCTL`, `PA10_PDIO`; TRM §6.5.7-6.5.8).
- Every function in the table is one the manual offers on that pin in this
  package (Table 4.1-29). The USB pins are dedicated and need no setting
  (Table 4.1-29; TRM §4.3, p. 175).

## The LED strip

- `[vendor-behaviour]` 22 LEDs on one data line, driven from PA.10, in the
  WS2812 format: 24 bits per LED, most significant bit first.
- `[usb]` Bytes 4 to 6 of the colour report are red, green and blue
  ([protocol.md](../protocol.md)). `[vendor-behaviour]` On the wire the vendor
  firmware sends them as green, red, blue.
- `[vendor-behaviour]` The waveform comes from USCI0 in SPI master mode: 8-bit
  words, most significant bit first, clock mode 0 (SCLKMODE 0), suspend
  interval SUSPITV 0, which leaves no idle time between bytes (the minimum
  setting; TRM §6.19.5.6, p. 862), and clock divider CLKDIV 3 in `USPI_BRGEN`.
  Only the data line is routed to a pin. Each LED bit is one SPI byte: `c0`
  for a 0 and `fc` for a 1.
- With PCLK at 48 MHz (below), CLKDIV 3 gives a 12 MHz divided clock and a
  6 MHz SPI clock, half of it (TRM §6.19.5.3, p. 859; `USPI_BRGEN`, p. 873).
  So one SPI bit is 167 ns and one LED bit is 1.33 µs (750 kHz): a 0 is high
  for 333 ns, a 1 for 1.0 µs. This is computed from the settings above, not
  measured.
- `[vendor-behaviour]` A frame is 22 × 24 = 528 bytes, followed by one zero
  byte; the zero byte is an inference, not confirmed. After a frame the line
  stays low for at least about 100 µs before the next one starts.
- A frame with its zero byte takes about 0.71 ms at 6 MHz. This is computed
  from the settings above, not measured.
- `[vendor-behaviour]` When the host stops sending USB start-of-frame packets
  (bus suspended or host gone) for about 0.1 s, the vendor firmware sends one
  all-black frame and sends no more until the packets return.
- `[vendor-behaviour]` On the paths checked, the vendor firmware never drives
  the LEDs above about 43 % of full scale, presumably to keep the strip's
  current within the power budget.

## The tilt sensor

- `[vendor-behaviour]` An accelerometer on I2C0 at 100 kHz (SCL on PB.5, SDA
  on PB.4), 7-bit address `18`.
- `[vendor-behaviour]` Transfers are register-addressed. A write is START,
  `30`, register, value, STOP. A read is START, `30`, register, repeated
  START, `31`, then the data bytes, each acknowledged except the last, then
  STOP.
- `[vendor-behaviour]` Register `00` reads `87`; with any other value, or any
  failed transfer during setup, the vendor firmware leaves the sensor alone and
  turns its interrupt off.
- `[vendor-behaviour]` Setup, in order: `b6` to register `14` (soft reset),
  about 0.3 s of waiting, the ID read, then `0f` ← `03`, `10` ← `09`, `34` ←
  `04`, `17` ← `10`, `1a` ← `01`, `20` ← `00`, `21` ← `0e`.
- `[vendor-behaviour]` Data: six bytes read from register `02` onwards: X, Y,
  Z, each low byte first. Each axis is a 12-bit two's complement value, the
  high byte times 16 plus the top four bits of the low byte. Bit 0 of each low
  byte says the axis holds new data.
- `[vendor-behaviour]` The vendor firmware decides one state from the X axis
  and the other from the Y axis: X for horizontal and Y for vertical.
  `[vendor-app]` The app reads a state of 1 as horizontal
  ([protocol.md](../protocol.md), "Input: tilt"); which pose it draws for
  each state has not been watched on a real Base yet.
- What the two states are as poses: horizontal and vertical are the two ways
  round the Base can stand, not "lying down" and "upright". With the Base
  leaning back on its stand, gravity pulls along one of the two axes in the
  board's plane: X when it stands horizontal and Y when it stands vertical.
  This is an inference: the case has not been opened and the sensor's
  mounting has not been seen.
- `[vendor-behaviour]` PB.3 is set to interrupt on a falling edge, with the
  GPIO de-bounce on (`GPIO_DBCTL`: clocked from the 38.4 kHz LIRC, sampling
  every 4 clocks, about 0.1 ms), and the vendor firmware reads the sensor when
  it fires. The setup asks the sensor for a new-data interrupt on its INT1
  output (registers `17` and `1a`), so PB.3 is very likely wired to INT1. This
  is an inference.
- Likely part: a Sensortek STK8BA53. `[vendor-behaviour]` The register layout
  the vendor firmware uses matches Sensortek's STK8BA5x family as the Linux
  `stk8ba50` driver describes it (range at `0f`, `03` meaning ±2 g; bandwidth
  at `10`; soft reset `b6` at `14`; new-data interrupt enable `10` at `17`;
  interrupt map at `1a`; data from `02`). The 12-bit samples rule out the
  10-bit STK8BA50. That the STK8BA53's ID is `87` has not been checked
  against its datasheet. This is an inference; the package marking will
  settle it.
- `[vendor-behaviour]` At the range the vendor firmware sets (±2 g), a sample
  is 1024 counts per g: an axis pointing straight along gravity reads about
  1024. Sensortek's "STK8BA58" datasheet, Rev 1.0 (2019), whose text covers the
  STK8BA5x family, gives the same figure. It is cited for the
  scale only; the ID check above is still open.

## The clock

- `[vendor-behaviour]` Everything runs from the internal 48 MHz oscillator
  (HIRC): HCLK is HIRC divided by 1 (`CLK_CLKSEL0` HCLKSEL 111), PCLK0 and PCLK1
  equal HCLK (`CLK_PCLKDIV` left at reset; TRM p. 210), and the USB device
  clock is HIRC divided by 1 (USBDSEL 0; TRM §6.2.9, p. 198).
- `[vendor-behaviour]` No crystal is used: the high- and low-speed crystal
  oscillators are never enabled and PF.2 to PF.5 are never given their
  crystal functions.
- `[vendor-behaviour]` USB runs crystal-less: once start-of-frame packets
  arrive, the vendor firmware turns on HIRC auto-trim to 48 MHz with the USB
  start-of-frame as reference (`SYS_HIRCTRIMCTL` FREQSEL 01, REFCKSEL 1; TRM
  §6.3.13, p. 282).
- `[vendor-behaviour]` An undocumented register at offset 0x118 of the system
  manager's block (SYS) appears to hold the HIRC trim. The manual does not
  describe it.
- `[vendor-behaviour]` The vendor firmware also starts the PLL (from HIRC/4,
  asking for 96 MHz) but takes no clock from it. It uses no watchdog.

## USB

- The USB pins are dedicated (pins 33 to 36, above; TRM §4.3, p. 175).
- `[vendor-behaviour]` The vendor firmware uses the chip's own pull-up on D+
  (`USBD_ATTR` DPPUEN; TRM p. 964) and the VBUS detection on USB_VBUS
  (`USBD_VBUSDET`). It holds the bus in SE0 (`USBD_SE0`) until it is ready to
  be enumerated.
- `[vendor-behaviour]` Nothing on the chip drives a USB hub: no pin is used as
  a hub reset, hub enable or power switch.

### The hubs

The Base is also a tree of USB hubs, which the chip above is only one device
on. Seen from a host with one Base and five Modules attached (2026-12-10):

- `[usb]` Nine hubs, all the same: USB id `067b:2586` (Prolific), four ports
  each, USB 2.0 high speed. Each describes itself as self-powered and asks
  the host for 100 mA.
- `[usb]` One hub is at the top, on the cable to the host. Each of its four
  ports holds another hub, and the hub on its port 1 holds four more. Seven
  hubs are left with ports for devices: 28 ports.
- `[usb]` The Base's own chip is a device on one of those ports (top hub,
  port 1, port 4, port 4). Each attached Module was on a port of its own,
  under a different hub from every other Module.
- `[usb]` What the units declare to the host: the Base, Fader and Knob are
  full-speed devices asking for 100 mA; the Key and Dial are high-speed
  devices asking for 288 mA. All five say they are bus-powered.
- `[usb]` A Module under one of the four deeper hubs is three hubs away from
  the host's port. USB allows five hubs in a row, so a hub attached there
  can have one more hub behind it, and no more, when the Base is plugged
  straight into the computer.
- `[usb]` A Roller attached on 2026-12-11 declares the same as the Fader and
  Knob: full speed, 100 mA, bus-powered. It was on a port of the hub that
  also holds the Base's own chip, so that hub serves pads as well.
- `[usb]` The three spare USB-C sockets are not downstream USB ports, as far
  as one test shows (2026-12-11). With the host's cable in one socket, a
  bus-powered USB-C flash drive, which the host enumerates when plugged
  straight into it, was put into each of the other three sockets in turn.
  The host saw no new device and its kernel logged nothing. Which socket
  held the host's cable, and whether the drive had power in a spare socket,
  were not recorded.

## The debug pins

- `[board]` The debug header `SWD1` is five plated holes in a row beside the
  chip, 2.54 mm apart, hole 1 at the square pad. Traced by continuity on one
  Base (board marked `10-M0064-C0-2.1`, 2026-12-13): 1 is the 3.3 V supply
  (it reaches the 3.3 V regulator's tab), 2 is ICE_DAT (pin 25), 3 is ICE_CLK
  (pin 26), 4 is nRESET (pin 24), 5 is ground (it reaches a USB-C socket's
  shell). Other public notes give ground fourth and reset fifth; on this
  board they are the other way round.
- `[board]` The supply between holes 5 and 1 read 3.3 V with the Base
  plugged in.
- `[vendor-behaviour]` The vendor's application never changes the function of
  PF.0 or PF.1. It does not write `SYS_GPF_MFPL` or `SYS_GPF_MFPH` at all, and
  it touches no port F register. The pins keep their reset function, ICE_DAT
  and ICE_CLK (reset value 0xEE; [m032.md](m032.md), "Debug pins").
- `[vendor-behaviour]` It also never sleeps or enters power-down, runs no
  watchdog, and never enables configuration-word updates, so it cannot change
  the lock or ICE-lock settings.
- **So a probe should attach to the running Base without holding nRESET.**
  Two things the image cannot show: the loader in LDROM, which is not in the
  image and runs at least during updates (and at every power-up if the chip is
  set to boot from it), and the ICE lock bit ICELOCK in CONFIG0, which can
  turn the debug port off whatever the pins do (TRM §6.4.4, p. 328). If a
  probe cannot attach, stop: attaching under reset is a separate procedure
  with its own review.
- How this was checked: every instruction path of the application was
  followed with register values tracked, listing every store that reaches the
  system-control block; separately, the whole image was searched, regardless
  of what is code, for the register's address in any form, for every way the
  block's base address can be built, and for every store whose offset could
  land on the register. Helpers that take a port or a register address were
  checked at every call. Nothing writes either register.

## Inputs

- `[vendor-behaviour]` The only pin the vendor firmware uses as an input is
  PB.3, the tilt sensor's interrupt. It reads no other pin, uses no ADC
  channel, and never reads UART0's receiver. No button or detect line is
  read.
- `[vendor-behaviour]` The log on PA.5 carries a start-up banner, the firmware
  version, the sensor ID and fault reports.

## Unresolved

- The marking on the chip (M032LE3AE expected).
- Whether the LDROM loader moves PF.0 or PF.1, and how CONFIG0 is set
  (ICELOCK, LOCK).
- The tilt sensor part: STK8BA53 is likely; the ID `87` and the meaning of
  the writes to `20`, `21` and `34` are not confirmed.
- That PB.3 is wired to the sensor's INT1 (inferred, not traced).
- How the tilt sensor is mounted, and so which poses the two tilt states
  are (inferred, not seen).
- Where PA.5 and PA.4 (the log UART) go on the board.
- Whether the board has a crystal at all (the firmware uses none).
- The LED part and its supply. The vendor's 1.0 µs high time for a 1 is above
  the 0.8 µs ± 0.15 µs commonly given for the WS2812B, though the shipped
  product works with it.
- What the pins left at their reset state connect to.
- The hubs, beyond what a host sees ("The hubs", above): which pad on the top
  face goes to which hub port, and in what order a pad's four contacts are;
  whether a port's power can be switched or is limited, and at what current;
  what the four USB-C sockets connect to, the two marked DisplayPort
  included, beyond the three spare ones not taking a flash drive; and where
  the hubs' own power comes from, given that they call themselves
  self-powered on a Base with one cable.
