# Ice Cold MasterHub firmware

Ice Cold's independent, open-source firmware for the Cooler Master MasterHub,
a modular USB controller made of a Base and snap-on Modules (Key, Fader, Knob,
Dial, Roller).

Ice Cold is unofficial. It is not made, endorsed or supported by Cooler
Master. "MasterHub" and "Cooler Master" belong to their owners and are used
here only to say which hardware this is for.

**Experimental: no firmware from here has run on a MasterHub.** Firmware
written to a device can leave it dead for good. No way back to Cooler Master's
firmware has been written down or tried here: the backup procedure only reads
the Base's flash, and there is no restore procedure yet. That backup means
opening the Base and soldering to its board, which can damage it and may end
its warranty. Whatever you do with this is at your own risk, and it comes with
no warranty ([LICENSE](LICENSE)). Results from real hardware will be written
here when there are some.

**A work in progress, and your help is very much appreciated.** Contributions,
feedback and testing all are:

- **Read it, build it, run its tests**, and say what you found: in
  [Discussions](https://github.com/travispulley/icecold-masterhub/discussions)
  or in an issue here.
- **Send a change**: [CONTRIBUTING.md](CONTRIBUTING.md) says how, and where
  a fact about the hardware may come from.
- **Please share it.** If you know someone with a MasterHub, or a place where
  its owners talk, pass this on: a star, a post or a link is how it finds the
  people it is for.

The tools here are developed on Linux first. Windows and macOS support are
possible, and will come after it.

Ice Cold has two more repos:
[`icecold-masterhub`](https://github.com/travispulley/icecold-masterhub), the Linux Service that drives a
MasterHub on its stock firmware, and
[`icecold-masterhub-accessories`](https://github.com/travispulley/icecold-masterhub-accessories),
accessories you make yourself: printed parts so far, with room for boards.

## Status

No firmware runs on hardware yet. The firmware's logic is written and tested
on the PC: `mh-protocol` parses the USB HID reports the Base, Fader, Knob and
Roller receive and builds their replies
([docs/protocol.md](docs/protocol.md)), and `mh-lighting` draws the Effects
([docs/lighting.md](docs/lighting.md)) and `mh-core` is the Base's behaviour
built from them: reports in, frames and replies out
([docs/core.md](docs/core.md)). `mh-core` also holds the Roller's behaviour:
the encoders' pins in, turn reports out. All three are `no_std` and touch no
hardware.

Two things here do touch real hardware, both read-only, to back up the Base's
flash before any firmware of ours goes near it: `tools/base-info` reads what
the Base reports about itself over USB, and `tools/probe` reads the Base's chip
through a debug probe. The procedure is
[docs/backup-and-restore/base.md](docs/backup-and-restore/base.md).

## Layout

- `crates/mh-protocol`: report parsing and replies, and the USB identity:
  ids, strings, descriptor fields and the HID report descriptors.
- `crates/mh-lighting`: Effects, single LEDs on a colour or a timeline of
  their own, brightness and the drive limit, without hardware.
- `crates/mh-core`: the Base's and the Roller's behaviour without the chip:
  what it does with each report, the frames it draws, the tilt rule, the
  silent-host check, bus time and the commit of per-LED changes, the
  accelerometer stream and the Roller's turn counting.
- `crates/m032-pac`: the registers of the Base's chip, the Nuvoton M032LE3AE,
  written from Nuvoton's manual.
- `tools/mh-backup`: the safety gate for the flash backup. `check-cfg` refuses
  an OpenOCD command file that could write, erase or reset; `verify-m032`
  decides whether two reads are a real, complete backup; `vendor-image` checks
  Cooler Master's update file and takes the application image out of it.
- `tools/base-info`: a Python script that reads the Base's feature reports
  `2d` to `36` (versions, checksums, serial) as JSON, and the udev rule that
  lets it run without root.
- `tools/probe`: the OpenOCD container recipe, its one command file, the
  wrapper `read-m032.sh` that runs it, and the udev rule for the probe.
- `docs/protocol.md`: the reports a host can send and what comes back.
- `docs/lighting.md`: what each Effect draws, and the drive limit.
- `docs/per-led.md`: the contract for giving every LED a colour or a timeline
  of its own, on a clock all units of one MasterHub share.
- `docs/core.md`: the calls a firmware binary makes on the core, and what is
  not in it yet.
- `docs/provenance.md`: how facts about the hardware get into this repo.
- `docs/hardware/base.md`: what the Base's board needs from its firmware.
- `docs/hardware/roller.md`: what the Roller's board needs from its firmware.
- `docs/hardware/m032.md`: the chip, as Nuvoton's manual describes it.
- `docs/backup-and-restore/base.md`: the procedure for backing up the Base's
  flash.
- `docs/backup-and-restore/tool-review.md`: why the backup tools cannot write,
  erase or reset the chip.

## Building

The toolchain is pinned in `rust-toolchain.toml` (Rust 1.99.0, with the
`thumbv6m-none-eabi` target). The check, which must pass before a change goes
in:

```
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

The `no_std` crates also build for the chip:

```
cargo build -p mh-protocol -p mh-lighting -p mh-core -p m032-pac --target thumbv6m-none-eabi
```

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. It explains what may and may
not come from the vendor's own firmware.

## Licence

Copyright Travis Pulley. This work is under the Mozilla Public License 2.0: use
it, change it and build on it freely, and if you pass on a changed version of a
file from here, share that file's changes under the same licence. See
[LICENSE](LICENSE).
