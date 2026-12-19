# Contributing

Thanks for helping. Two things matter before anything else: where facts come
from, and the words used for the hardware.

## Provenance

This firmware is written from scratch. The full rule is in
[docs/provenance.md](docs/provenance.md). In short:

- A fact enters this repo as a sentence in our own words, tagged with how it
  was learned: `[board]` measured on the board, `[usb]` seen over USB,
  `[vendor-behaviour]` read from what the vendor firmware does,
  `[vendor-app]` read from what Cooler Master's own host software does or
  sends.
- No vendor bytes, no decompiler output, no addresses inside vendor images and
  no vendor artwork, in code, docs, issues, pull requests or commits; do not
  paste or attach any of them. The only vendor text allowed is what a host or
  loader must see to interoperate (the USB identity, the image identity
  string).
- What may come across from reading the vendor firmware or the vendor's host
  software: what a host can see or the hardware needs (pins, registers, report
  bytes, LED counts, the flash map, limits that keep the hardware safe). What
  may not: how the vendor's code does its work. Effects, filters and
  algorithms are written fresh.

If you are unsure whether something may come across, ask in the issue first,
without including the material.

## Words

- Base: the hub unit.
- Module: a snap-on unit (Key, Fader, Knob, Dial).
- Light: one separately set piece of Lighting.
- Effect: what a Light does over time.
- Lighting: all the Lights together.

Please do not use "LED zone", "mode" or "animation" for these.

## Code

- This check must pass:

  ```
  cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
  ```

- `mh-protocol` stays `no_std`, with no dependencies and no `unsafe`.
- Tests come first: a new report layout or reply gets a failing test before
  its code.

## Licence

By contributing you agree your work is licensed under the Mozilla Public
License 2.0, as the rest of the repo is. See [LICENSE](LICENSE).

## How a change gets in

This repo is a published snapshot of the tree the work is done in. A pull
request is welcome and is read here, but it is not merged with the button: it is
applied to the working tree with its author kept, and comes back in the next
export, whose commit names you with a `Co-authored-by` line. The pull request
is then closed with a link to that export.
