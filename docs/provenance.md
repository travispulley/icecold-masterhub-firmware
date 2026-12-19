# Provenance

This firmware is written from scratch. Every fact about the hardware that goes
into it has to arrive in a way that keeps it that way.

## The rule

A fact enters this repo as a sentence in our own words, tagged with how it was
learned:

- `[board]` measured on the board.
- `[usb]` seen over USB.
- `[vendor-behaviour]` read from what the vendor firmware does.
- `[vendor-app]` read from what Cooler Master's own host software does or
  sends.

Example: "`[usb]` The Base answers a GET of report `2e` with the version
string." A reader can then tell where a claim came from and how far to trust
it.

## What must not be here

No vendor bytes, no decompiler output, no addresses inside vendor images and no
vendor artwork. This applies to code, docs, issues, pull requests and commits.

The only vendor text allowed is what a host or loader must see to interoperate:
the USB identity and the image identity string.

## The cautious line

Reading the vendor firmware is allowed, with a limit on what may come across.
The same limit applies to Cooler Master's own host software (`[vendor-app]`).

What may come across: what a host can see or the hardware needs. That means
pins, registers, report bytes, LED counts, the flash map, and limits that keep
the hardware safe.

What may not come across: how the vendor's code does its work. Effects,
filters and algorithms are written fresh, from a description of the result
wanted, not from the vendor's method.

## For issues, pull requests and commits

Describe what a device does, not what the vendor's code contains. Do not paste
vendor firmware, decompiler output or vendor artwork, and do not attach them.
If a fact needs one of the tags above, put it in the text.
