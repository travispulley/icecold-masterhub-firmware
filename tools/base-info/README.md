# base-info

`base-info.py` asks a MasterHub Base what it knows about itself and prints the
answer as JSON: the checksum and version of its loader, of the application it
runs and of its backup copy, its serial, and every reply in hex. The backup
procedure ([base.md](../../docs/backup-and-restore/base.md), step 1) records
this before the Base is opened.

```
uv run tools/base-info/base-info.py
```

The JSON goes to standard output; redirect it into a file of your own. It
holds your Base's serial, so keep it out of any repo you publish (this one
included). It needs only Python's standard library, so
`python3 tools/base-info/base-info.py` works as well. `--self-test` checks the
decoding on canned bytes and opens no device.

## It only reads

- It looks for the Base by its USB id, `[usb]` `2516:01f6`, among the hidraw
  devices (`/sys/class/hidraw/*/device/uevent`). It stops if it finds none, or
  more than one. There is no option to point it at anything else.
- The only request it knows how to send is a HID feature GET
  (`HIDIOCGFEATURE`), one for each of the report ids `2d` to `36`. That is
  what keeps it read-only: it has no code that sends an output report or a
  feature SET. `[vendor-behaviour]` On this firmware family these GETs are
  plain reads. It also opens the node read-only, but that is not the
  safeguard: the kernel lets a feature request through whatever the open
  mode.
- A reply that does not start with the id that was asked for, or is too short
  to decode, is listed under `errors` with its bytes, and is not decoded.

## Before you run it

Close any program that drives the MasterHub: Cooler Master's own app, or any
open-source driver or service. Start it again afterwards.

## Access without root

By default only root may open `/dev/hidraw*`. The udev rule beside this file,
`70-masterhub-hidraw.rules`, gives the user logged in at the computer access
to Cooler Master's USB devices. `[usb]` Their vendor id is `2516`. Install it
once:

```
sudo install -m 644 tools/base-info/70-masterhub-hidraw.rules /etc/udev/rules.d/
sudo udevadm control --reload
```

Then unplug the Base and plug it back in. If `base-info.py` still says it has
no access, check that the rule file is in `/etc/udev/rules.d/` and that you are
logged in at the computer itself (the rule grants access to the local
session's user).

## Output

| Key | What |
| --- | --- |
| `loader`, `application`, `backup` | From `2d`, `2e` and `2f`: `crc`, the 4 checksum bytes as a little-endian number in 8 hex digits (the form `mh-backup vendor-image` prints), and `version`. `null` if that GET gave no usable reply. |
| `serial` | From `30`. `null` if that GET gave no usable reply. |
| `raw` | Report id to the reply, in hex: 64 digits for a full 32-byte reply. |
| `errors` | Report id to the reason it is not in `raw`. The Base may not answer every id. |

`[vendor-behaviour]` The application's `crc` is the CRC32 of the application
image the Base runs, so it can be compared with what `mh-backup vendor-image`
prints for Cooler Master's update file.
