# The Roller

What the Roller's board needs from its firmware, as far as it is known. Tags
follow [provenance.md](../provenance.md): `[vendor-behaviour]` was read from
what the vendor firmware does, `[usb]` was seen over USB. Nothing has been
measured on the board yet.

## The chip

| Fact | Tag |
| --- | --- |
| The vendor image for the Roller is built for a Nuvoton M032LE, the chip family of the Base, Fader and Knob | `[vendor-behaviour]` |
| The marking on the chip (not read yet) | |

[m032.md](m032.md) describes the chip.

## USB

- `[usb]` Full speed, bus-powered, 100 mA declared, one HID interface,
  interrupt endpoints `81` in and `02` out, 64 bytes, 3 ms interval.
- The product id, the product string and the HID report descriptor are in
  [protocol.md](../protocol.md), "The Roller" and "USB identity".

## Pins

| Pin function | Connects to | Tag |
| --- | --- | --- |
| PB.5 and PB.4: GPIO input, de-bounced, interrupt on both edges | roller 0 (byte `d0`), an encoder | `[vendor-behaviour]` |
| PB.3 and PB.2: GPIO input, de-bounced, interrupt on both edges | roller 1 (byte `d1`), an encoder | `[vendor-behaviour]` |
| PA.4: UART0 receive | log UART, 115200 | `[vendor-behaviour]` |
| PA.5: UART0 transmit | log UART, 115200 | `[vendor-behaviour]` |
| all others | no pin function is set | `[vendor-behaviour]` |

- `[vendor-behaviour]` In each encoder pair the first pin named is the one
  whose edge the vendor code takes the direction from.
- `[vendor-behaviour]` All four encoder pins have the chip's input de-bounce
  switched on (about 0.2 ms) and interrupt on both edges.
- `[vendor-behaviour]` The log UART is UART0 on PA.4 (receive) and PA.5
  (transmit) at 115200, as on the Base.

## The rollers

- `[vendor-behaviour]` Direction: on roller 0 a step is `01` when the first
  pin leads the second and `00` when the second leads. Roller 1 is the other
  way round, so its encoder is presumably mounted as a mirror image.
- `[vendor-behaviour]` Limits of the vendor decoder, which ours does not
  share: an edge on a roller's first pin less than 3 ms after the previous one
  is ignored, and each ignored edge restarts the 3 ms, so a fast spin gives no
  reports at all; a step is lost when the previous report has not been
  collected yet; and no report is sent until the host has sent the HID Set
  Idle request.
- The report a turn becomes is in [protocol.md](../protocol.md), "Input:
  turns", which also records which roller is which and which way each turns
  for `00` and `01`, as heard on a Roller.

## The clock

- `[vendor-behaviour]` The 48 MHz internal oscillator, trimmed to the USB frame
  rate. No crystal is used.
- `[vendor-behaviour]` One timer ticks at 100 kHz to time the encoder edges.
- `[vendor-behaviour]` No ADC, I2C, SPI, PWM or watchdog is used, and there is
  no LED output of any kind.

## Unresolved

- The chip marking.
- Whether the board carries LEDs at all.
- The encoder part, and how many half cycles one click is, if the rollers
  click at all.
- Where the debug pins come out.
- The loader.
