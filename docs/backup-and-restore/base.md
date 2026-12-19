# Backing up the Base's flash

This is the procedure for taking a full, read-only backup of the Base's chip
(a Nuvoton M032LE3AE) before any firmware of ours goes near it. You open the
Base, solder three wires to its debug pads, and read the chip's flash twice
through a debug probe: a Raspberry Pi Pico running Raspberry Pi's debug-probe
firmware, or a Flipper Zero running its DAP Link app. Use one of the two.
Nothing in it writes to the Base.

Why each tool is safe: [tool-review.md](tool-review.md). The chip:
[m032.md](../hardware/m032.md). The board: [base.md](../hardware/base.md).

Allow two to three hours. Do the steps in order. Each step says what to do,
what you should see, and what means **STOP**.

## Read this first

**STOP means:** stop following this document. Do not run the read again, do
not change a setting, and do not try another tool. Then:

1. Make the probe safe.
   - A Pico: unplug the Pico from the computer.
   - A Flipper has a battery and keeps running with its cable out, so for a
     Flipper do this instead, in order. (a) If it is on (its screen is lit),
     press Back, short presses, until it shows its own menu: leaving the DAP
     Link app releases the pins it was driving. Then unplug its cable, if it
     is still in. (b) Switch it off: Main Menu, Settings, Power, Power OFF,
     confirm with Right; the screen goes dark. If it is already off (this
     document switched it off earlier: step 5, step 6 before its Flipper item
     2, or a switch-off in steps 7 to 9), leave it off, and do not hold Back:
     holding Back for three seconds switches it on. Leave the wires in the
     Flipper's header for now. (c) First, if the computer went off and the
     Base is still plugged into it, switch the computer back on, so that the
     Base has power again (after a smell in step 6 the Base stays unplugged,
     whatever the computer does). Then, if the Flipper is on (screen lit) and
     does not answer its buttons, hold Left and Back together for 5 seconds
     (Flipper's documented reboot), unplug its cable if it is still in, and do
     (b). If it still does not answer, hold Back for 30 seconds (Flipper's
     documented hard reboot) and do (b) once more. If it still does not
     answer: take no wire out, leave the Base as it is (plugged in, or, after
     a smell in step 6, unplugged and not plugged back in), keep the computer
     on and awake, go to item 5, and then item 6, which asks for a decision.
     Nothing is pulled from a Flipper that is on.
2. If the probe has run against the Base (step 7 or later):
   - A Pico: unplug the Base, wait five seconds and plug it back in, even if
     its Lighting looks normal: the chip keeps the probe's debug setting until
     it loses power. After that the Base works as before.
   - A Flipper (it is off now, item 1): unplug the Base, wait five seconds,
     and do not plug it back in yet: item 3 says when. The reason is the
     same: the chip keeps the probe's debug setting until it loses power.
3. A Flipper only, and only if its wires are in its header (a STOP in steps 1
   to 4 has none: then skip this item, and a Pico reader skips it too). The
   Flipper is off (item 1) and the Base must be unplugged (item 2 did that,
   if it applied; if not, unplug the Base now): take the three wires out of
   the Flipper's header, and tape each free end on its own, so that no end can
   touch another or anything on the board. Then nothing the Flipper does can
   reach the Base. Plug the Base back in only if it was plugged in when you
   STOPped (or item 2 applied) and nothing got warm or smelled, and after
   item 2's five seconds if it applied. A Base that was unplugged when you
   STOPped (steps 3 to 5, with the case open), or that got warm or smelled,
   stays unplugged.
4. If you closed a program that drives the MasterHub (step 1b or step 7),
   start it again.
5. Copy what the terminal showed into `$BACKUP/NOTES.md` ("Before you start"
   sets `$BACKUP`), with the step number. Keep every file.
6. Ask before going on: open an issue on this repo, with the step number and
   what you saw. Leave your serial number out: it appears in terminal output
   and in the backup folder's name. Do not attach the files in `$BACKUP`: they
   hold the vendor's firmware and your Base's serial. Nothing needs fixing on
   the spot.

**Never:**

- Never wire the VCC or NRST pad to anything (touching them with a meter
  probe in step 4 is fine), and never wire anything to the Pico's 3V3,
  3V3_EN, VSYS or VBUS pins.
- Never wire anything to the Flipper's pin 1 (5V) or pin 9 (3V3). The only
  header pins that get a wire are 10 (SWC), 11 (GND) and 12 (SIO).
- Never connect the Pico, or the Flipper, to the Base unless step 4b measured
  3.0 to 3.6 V.
- Never solder, or touch the board with the iron, while the Base or the Pico
  is plugged in, or while the wires are in a Flipper's header.
- Never put a wire into the Flipper's header, or take one out, unless the
  Flipper is switched off (Main Menu, Settings, Power, Power OFF; the screen
  dark) and its cable is out. That holds for the wires to the Base, and for a
  spare pin end used in step 5 only as a meter contact, joined to nothing.
  Pin 9 carries 3.3 V whenever the Flipper is on, cable or not, and pin 1
  carries 5 V whenever the cable is in.
- Never leave a switched-on Flipper wired to a Base that is not plugged in.
  A Flipper is switched on after the Base is plugged in, and switched off
  before the Base is unplugged (the rule at the end of step 2). While a
  switched-on Flipper is wired to the Base, keep the computer on and awake:
  it powers the Base.
- Never run any Flipper app other than DAP Link while the wires join the
  Flipper's header to the Base. Pins 10 and 12 are the Flipper's own debug
  port when no app has them, and another app may use them in any way.
- Never point any other probe software at the Base: not Nuvoton's ICP
  Programming Tool, not Nu-Link tools, not pyOCD, Keil or J-Flash. If the chip
  is locked, such tools may offer to erase it when they connect ("mass erase",
  "unlock"). That erases the loader, the serial and the factory data for good.
  OpenOCD run through `read-m032.sh` never offers or does that.
- Never answer yes to anything that offers to erase, unlock, program or
  "recover" the chip.
- Never run OpenOCD yourself, or with any other command file. Only
  `tools/probe/read-m032.sh` runs it.
- Never edit `tools/probe/m032-read.cfg`. The review covers it as it is.

## What you need

- The Base and its USB cable.
- A debug probe, one of:
  - A Raspberry Pi Pico (RP2040) or Pico 2 (RP2350), not a W model, with a
    micro-USB data cable. The chip name is printed on the Pico's large chip.
  - A Flipper Zero with a USB-C data cable, and either a phone with Flipper's
    mobile app or a computer with a Chromium-based browser (to install the
    DAP Link app, step 2).
- Three thin insulated wires, about 15 cm, and a way to join them to the
  Pico's pins (soldered, or female jumper ends on header pins). For a Flipper
  the wires need a male pin end on the probe side, because its header is a row
  of sockets (a pin from a jumper wire or a header strip).
- A soldering iron with a fine tip, flux, thin solder, Kapton tape, and tape
  or heat-shrink tubing to insulate loose wire ends.
- A multimeter with a DC volts range, a continuity beep and sharp probe tips.
- A phone or camera for photos.
- Cooler Master's firmware update file for the Base. Step 1e says where it
  comes from.
- A Linux computer with this repo cloned with git, and podman, cargo (from
  rustup), uv, jq and sudo. Steps 1e, 2a and 2d also need the network.

## Before you start: set these once

Open a terminal. The commands in this document are for bash: if your terminal
runs another shell, type `bash` first. Then run these five lines, with the
three paths changed to your own (the ones below are only examples). Every
command below uses them.

```
REPO=~/icecold-masterhub-firmware
BACKUP=~/masterhub-backup
UPDATE_FILE=~/Downloads/masterhub-base.sys
cd "$REPO"
[[ $BACKUP == /* ]] && echo "BACKUP ok: $BACKUP"
```

- `REPO` is where you cloned this repo. The `cd` line must not print an error.
- `BACKUP` is a private folder of your choosing, for one Base. Keep it outside
  any repo you publish: the backup will hold the vendor's firmware and your
  Base's serial. It must be a full path: starting with `~/` as above (the
  shell turns that into a path starting with `/`), or with `/`. A relative
  path would put the backup inside this clone. Step 1b creates the folder.
  Once the serial is known, step 1d moves everything into `base-` and the
  serial inside it, and `BACKUP` then names that folder.
- `UPDATE_FILE` is where you save Cooler Master's update file for the Base in
  step 1e. You do not need it before then.
- Use paths without spaces, `:` or `,`.

You should see `BACKUP ok:` and a path starting with `/`. **STOP** if it is
not printed.

If you open a new terminal later, run these five lines in it again. Then, if
you have done step 1d, run the lines at the end of step 1d. If you have done
step 1c but not 1d, do step 1c again.

## 1. Record what the Base reports, before you open it

`[vendor-behaviour]` The Base answers ten feature reports, `2d` to `36`.
Reports `2d`, `2e` and `2f` carry a checksum and a version for the loader, the
running application and a backup copy; `30` carries the serial.
`tools/base-info/base-info.py` reads all ten and changes nothing
([its README](../../tools/base-info/README.md)).

**1a. Let your user read the Base.** This needs sudo:

```
sudo install -m 644 tools/base-info/70-masterhub-hidraw.rules /etc/udev/rules.d/
sudo udevadm control --reload
```

Then unplug the Base's USB cable, wait five seconds and plug it back in. You
should see its Lighting come on as usual. **STOP** if it does not.

**1b. Ask the Base.** The Base is plugged in as usual. First close any program
that drives the MasterHub: Cooler Master's own app, or any open-source driver
or service. Then run:

```
mkdir -p "$BACKUP"
uv run tools/base-info/base-info.py > "$BACKUP/pre-open.json"
```

When it has finished, start that program again. If that program, or any
other, offers to update the Base's firmware, now or at any time before this
procedure is done, decline: an update writes to the chip, and this backup is
of what is on it now. Then look at the file:

```
jq . "$BACKUP/pre-open.json"
```

You should see:

- `base-info.py` prints nothing on the terminal. Its output went to the file.
- `jq .` shows `loader`, `application` and `backup`, each with a `crc` (8
  characters) and a `version`; a `serial`; `raw`, a 64-character hex string
  per report id from `2d` to `36`; and `errors`. The Base may not answer every
  id: an id listed under `errors` instead of `raw` is fine.

**STOP** if `base-info.py` says no Base was found, or `application` or
`serial` is `null`. If only `loader` is `null`, carry on, and leave
`--loader-crc` out in step 8.

If `base-info.py` prints any other message, it read nothing. Retry once:
check that only one MasterHub Base is plugged in (unplug any other), close the
program again, unplug the Base, wait five seconds, plug it back in, and run
the block again. (A message about access means step 1a's rule had not taken
effect yet; the replug applies it.) **STOP** if it prints a message again.

**1c. Check the serial.**

```
SERIAL=$(jq -r '.serial // empty' "$BACKUP/pre-open.json")
[[ $SERIAL =~ ^[A-Za-z0-9._-]+$ ]] && echo "serial ok: $SERIAL"
```

You should see `serial ok:` and the serial. **STOP** if it is not printed.

**1d. Make your backup folder** and move the file into it:

```
if [[ -z $SERIAL ]]; then
  echo "SERIAL is empty: do step 1c first. Nothing was done."
else
  BACKUP=${BACKUP%"/base-$SERIAL"}/base-$SERIAL
  mkdir -p "$BACKUP/photos"
  [[ -e ${BACKUP%/*}/pre-open.json ]] && mv -n "${BACKUP%/*}/pre-open.json" "$BACKUP/"
  ls "$BACKUP/pre-open.json"
fi
```

If `SERIAL` is empty, the block says so and does nothing: do step 1c, and
**STOP** if it does not print `serial ok:`. Otherwise its first line adds
`/base-` and the serial to `BACKUP`, but only if it is not there already, and
the `mv` never overwrites a file, so running the block a second time changes
nothing. You should see the path of `pre-open.json` printed back, in a folder
named `base-` and your serial. From here on, `$BACKUP` is that folder.

Write the serial down. If you open a new terminal later, run the five lines
under "Before you start" in it, and then these three, once. They take the
serial from the file, not from your typing, and change `SERIAL` and `BACKUP`
only if the serial passes the check:

```
S=$(jq -r '.serial // empty' "$BACKUP"/base-*/pre-open.json)
[[ $S =~ ^[A-Za-z0-9._-]+$ ]] && SERIAL=$S && BACKUP=$BACKUP/base-$S && echo "serial ok: $SERIAL"
ls "$BACKUP/pre-open.json"
```

You should see `serial ok:` and the serial you wrote down, then the path of
`pre-open.json`. If not, the `BACKUP` line you ran under "Before you start" is
not the one you used the first time: run the five lines there again with the
same `BACKUP` as the first time, then these three. **STOP** if they still do
not show your serial and the file.

**1e. Get the vendor image and check it is the application the Base runs.**
Step 8 compares the backup with the vendor's own application image. It comes
from Cooler Master's firmware update file for the Base.

Where the update file comes from: `[vendor-app]` Cooler Master publishes the
current firmware for each unit on its update server, and its own app
downloads it from there. Asked for the Base's current firmware, the server
answers with a version (`2.0.4.0` on 2026-12-09) and the path of the file:
`/assets/devices/ebf5c18b-0386-5dba-ba01-498ffdae2908/firmwares/` followed by
the version and `.sys`. Public community projects that work with the
MasterHub document the server's address. Download the Base's file and save it
where `UPDATE_FILE` points. As in step 1b: if any app offers to update the
Base's firmware, decline.

Then take the image out of the update file, and print the checksum the Base
reported in step 1b. The first time, `cargo` builds `mh-backup` before it
runs: that needs the network, takes a few minutes and prints nothing while it
works.

```
cargo run --quiet --locked -p mh-backup -- vendor-image "$UPDATE_FILE" \
  --out "$BACKUP/vendor-application.bin"
echo "exit $?"
jq -r .application.crc "$BACKUP/pre-open.json"
```

`[vendor-behaviour]` The application checksum the Base reports (GET `2e`,
`application.crc` in the file) is the CRC32 of its application image, the
same value Cooler Master's update file carries for that image. So the two must
be equal.

You should see `vendor image written:`, then an `identity`, a `length` and a
`crc32` line, `exit 0`, then one line of 8 characters from `jq`. The 8
characters after `crc32` must be the same as the last line.

| Exit | Message | What to do |
| --- | --- | --- |
| 0 | The `crc32` line equals the last line | Go on to step 2. |
| 0 | The `crc32` line differs from the last line | **STOP.** The Base runs a different version than the file. Do not go looking for other files without understanding why, and do not update the Base's firmware to make them match. |
| 11 | `not an update file: ...` | Nothing was written. The download is incomplete or is not the Base's update file. Download it again once and run the block again. If it ends the same way, **STOP**. |
| 1 | `cannot read ...` | Nothing was written. `UPDATE_FILE` does not point at the file. Run only the `UPDATE_FILE=` line from "Before you start" again, with the right path (the other lines there would reset `BACKUP`), then run the block again. If it ends the same way, **STOP**. |
| 1 | `error: a value is required for '<UPDATE_FILE>'` | Nothing was written. `UPDATE_FILE` is empty in this terminal. Run only the `UPDATE_FILE=` line from "Before you start" again, then run the block again. If it ends the same way, **STOP**. |
| 1 | `... already exists; it is never overwritten` | You have run this block before. Delete that file with `rm "$BACKUP/vendor-application.bin"` and run the block again. |
| 1 | `cannot write ...` | **STOP.** |
| anything else | for example `cargo` could not build `mh-backup` (its error is above the `exit` line) | **STOP.** |

## 2. Prepare the probe and the tools

This step does not touch the Base.

Which probe? A Pico: do 2a and 2b. A Flipper Zero: skip 2a and 2b, and do "2a
and 2b for a Flipper Zero", which comes after 2b. Both then go on with 2c. Use
only one probe: if a Pico and a Flipper running the app are both plugged in,
`read-m032.sh` stops and reads nothing.

**2a. Get the debug-probe firmware (Pico).** From Raspberry Pi's debugprobe
release v2.3.1,
<https://github.com/raspberrypi/debugprobe/releases/tag/debugprobe-v2.3.1>,
download the file for your board:

| Board | File | SHA-256 |
| --- | --- | --- |
| Pico (RP2040) | `debugprobe_on_pico.uf2` | `6649ebba11df46cfa6cfa1faec9706bd21303893cf3f1e40067284bd4e3792d4` |
| Pico 2 (RP2350) | `debugprobe_on_pico2.uf2` | `98cbb993872e4bb7bf7ac064cef8986cda171b9e783ef6ce1544873d7b704621` |

Run `sha256sum` on the downloaded file. You should see the value in the
table. **STOP** if it differs.

**2b. Put it on the Pico.** Hold the Pico's BOOTSEL button, plug the Pico into
the computer, then let go. A drive appears (`RPI-RP2` for a Pico, `RP2350`
for a Pico 2). Copy the `.uf2` file onto it. The drive disappears by itself:
that is the Pico restarting as a probe. Then run:

```
lsusb -d 2e8a:000c
```

You should see one line with `2e8a:000c`. **STOP** if there is none.

**2a and 2b for a Flipper Zero.** Instead of 2a and 2b. Pico users skip this.

1. Get the app. It is "DAP Link", category GPIO, in Flipper's own app
   catalog. Install it from Flipper's mobile app (tap Apps, find DAP Link, tap
   Install), or from Flipper Lab, <https://lab.flipper.net>, in a
   Chromium-based browser (connect the Flipper by its USB cable, click Apps,
   find DAP Link, click Install). It then sits under Main Menu, Apps, GPIO.
   Afterwards disconnect the Flipper in Flipper Lab, and close qFlipper and
   any serial terminal: the app will not start while another program or the
   phone holds the Flipper (item 2).

   The version reviewed is 1.4 (Flipper's public catalog lists DAP Link at
   1.4, checked 2026-12-09). Flipper's documentation says an app's detail page
   in the mobile app and in Flipper Lab shows its release version: tap or
   click the app before you install it. If it shows a version other than 1.4,
   **STOP**: that version was not reviewed, and using it is a decision to ask
   about first. If DAP Link is already on your Flipper, treat it like a new
   install: install or update it from the catalog, so that the version on the
   detail page is the one on the device. If you cannot see a version, or
   cannot do that, write it in `$BACKUP/NOTES.md` and go on: the app's source
   folder was checked, on 2026-12-09, to be identical to the one reviewed
   ([tool-review.md](tool-review.md), "The probe itself").

   There is no checksum to compare. Flipper's documentation mentions none for
   an app, and nothing in the install steps shows one, so there is nothing
   like the table in 2a. What stands in for it: `read-m032.sh` accepts only a
   device that says it is a DAP Link adapter (USB id `0483:5740` and the
   product string `Combined VCP and CMSIS-DAP Adapter`), and the dry run in 2f
   shows that OpenOCD talks to it. Neither proves that the build the catalog
   serves is the source the review read
   ([tool-review.md](tool-review.md), "The probe itself").
2. Start the app. Plug the Flipper into the computer. On the Flipper choose
   Main Menu, Apps, GPIO, DAP Link. The top line of its screen starts with
   `DAP Link`. With the cable in and the computer connected, it reads `DAP
   Link Connected` (later `DAP Link V1 Connected` or `V2`, once OpenOCD has
   talked to it); that is a first sign the computer sees the app, and the line
   in item 4 is the check. If it shows `Connection is active!` and `Disconnect
   from PC or phone to use this function.` instead, another program or the
   phone holds the Flipper: close it (qFlipper, a serial terminal, Flipper
   Lab, the phone's connection) and start the app again.
3. Set the pins. The app uses pins 2 and 3 for the clock and data wires each
   time it starts, and does not remember a change: you must make this setting
   every time you start the app. On the DAP Link screen press Left (Config).
   The Config list reopens on the line you last selected, so press Up until
   the first line, `SWC SWD Pins`, is the selected one: Right changes
   whichever line is selected. It says `2,3`. Press Right until it says
   `10,12`. The change takes effect at once. To see it twice over, scroll down
   to `Help and Pinout` and press OK: under SWD it must say `SWC: 10 [SWC]` and
   `SWD: 12 [SIO]`. Back goes from the pinout to the Config list, and from the
   Config list to the DAP Link screen: press it until you are on the DAP Link
   screen, and no further. On the DAP Link screen Back leaves the app, and
   the setting is forgotten.
4. Check the computer sees the app. `lsusb` shows the same name for the
   Flipper's id (`0483:5740`) with the app and without it, so `lsusb` cannot
   tell. This line reads the device's own product string instead, the string
   `read-m032.sh` checks:

   ```
   grep -l -x 'Combined VCP and CMSIS-DAP Adapter' /sys/bus/usb/devices/*/product
   ```

   You should see one line: a path ending in `/product`. If there is none,
   look at the Flipper: the DAP Link screen must be showing (item 2). Start the
   app and run the line again. **STOP** if there is still none, or if there
   are two lines.

**2c. Let your user reach the probe.** Like step 1a, this needs sudo:

```
sudo install -m 644 tools/probe/71-debug-probe.rules /etc/udev/rules.d/
sudo udevadm control --reload
```

Unplug the Pico and plug it back in. A Flipper: press Back until it shows its
own menu, then start the app again (the computer then sees a new device, and
the rule applies to it) and set the pins to `10,12` again (item 3 above). Then,
for a Pico:

```
getfacl "$(lsusb -d 2e8a:000c | sed -E 's|^Bus ([0-9]+) Device ([0-9]+):.*|/dev/bus/usb/\1/\2|')"
```

This takes the probe's bus and device numbers from `lsusb` (a line starting
`Bus 003 Device 045` becomes `/dev/bus/usb/003/045`) and shows who may use
that device node. A first line `Removing leading '/'` is normal. You should
see a line `user:` followed by your user name and `rw-` (`user:<you>:rw-`).
That named-user line is the one that proves your user may use the probe. The
line `user::rw-`, with no name between the colons, is the device's owner
(root) and proves nothing. **STOP** if there is no `user:<you>:rw-` line.
(With no probe plugged in, or two, `getfacl` finds no such file and shows no
`user:` line, so that is a STOP too.)

For a Flipper, with the app running:

```
for p in $(grep -l -x 'Combined VCP and CMSIS-DAP Adapter' /sys/bus/usb/devices/*/product); do
  d=${p%/product}
  getfacl "$(printf '/dev/bus/usb/%03d/%03d' "$((10#$(<"$d/busnum")))" "$((10#$(<"$d/devnum")))")"
done
```

This finds the Flipper by its product string, as 2a and 2b for a Flipper did,
and takes the bus and device numbers from the device's own `busnum` and
`devnum` files. You should see the named-user line, `user:<you>:rw-` (not
`user::rw-`), once. **STOP** if there is none, or if there are two. (With the
app not running there is no device, the loop prints nothing, and that is a
STOP too.)

**2d. Build the OpenOCD image.** Once; it needs the network and takes a few
minutes:

```
podman build --label masterhub.containerfile-sha256=$(sha256sum tools/probe/Containerfile | cut -d' ' -f1) \
  -t localhost/masterhub-openocd:0.12.0-3b2 tools/probe
```

You should see `Successfully tagged localhost/masterhub-openocd:0.12.0-3b2`
at the end. **STOP** and report if the build fails. Do not try another base
image, another OpenOCD version or a different build command: the review covers
only this one.

**2e. Build the backup checker.**

```
cargo build --locked -p mh-backup
```

You should see `Finished`.

**2f. Try the probe with nothing attached.** The probe is plugged in and wired
to nothing: the Pico, or the Flipper with the app running and its pins set to
`10,12`. Run:

```
tools/probe/read-m032.sh ~/read-m032-dry-run
```

You should see `ok: ... is on the allow list`, a `probe:` line, OpenOCD
starting and finding the probe (`CMSIS-DAP: Interface ready`), then failing
to find a chip (`Error connecting DP: cannot read IDR`). The script ends with
`read-m032: STOP: OpenOCD failed in read 1 (exit 1)` and an empty `read1`
folder. Here, and only here, that ending is the expected one: nothing is
wired. Then remove the folder:

```
rm -r ~/read-m032-dry-run
```

The `probe:` line says which kind the script found: `Raspberry Pi Pico
(debugprobe)` for the Pico, `Flipper Zero (DAP Link app)` for the Flipper. A
Flipper's dry run ends the same way. That has been seen once: on 2026-12-10
one Flipper running the DAP Link app, wired to nothing, was run through this
script. OpenOCD said `Using CMSIS-DAPv2 interface`, `CMSIS-DAP: FW Version =
2.0.0` and `CMSIS-DAP: Interface ready`, then failed with `Error connecting
DP: cannot read IDR`, and the script ended with the line above and an empty
`read1` folder. Your own dry run is still the proof for your Flipper. **STOP**
if the OpenOCD part of a Flipper's dry run ends any other way than the one
above. (The script's own messages, which come before OpenOCD starts, are
dealt with next.)

If the script ends differently: a message about the image means step 2d; "no
access" means step 2c; "no debug probe found" means the Pico is not plugged in
or not running the probe firmware (step 2b), or, for a Flipper, that the app is
not running (check it with the line in item 4 of "2a and 2b for a Flipper
Zero"). `STOP: 2 debug probes found` (or a larger number) means more than one
probe is there, for example a Pico and a Flipper with the app running: make
the extra one safe (a Pico: unplug it; a Flipper: Back until its own menu), and
run again. **STOP** for any other ending.

The Pico's pins, from the debugprobe firmware's source
(`include/board_pico_config.h` in v2.3.1; its README does not list them; the
same pins on the Pico 2):

| Signal | Pico GPIO | Pico pin (physical) |
| --- | --- | --- |
| SWCLK | GP2 | 4 |
| SWDIO | GP3 | 5 |
| GND | | 3 |
| Reset output | GP1 | 2: leave it unconnected |

To find the physical pins: hold the Pico with its components facing you and
its USB connector at the top. Pin 1 is the top pin on the left side; pins 1 to
20 run down the left side, pins 21 to 40 up the right side. So the wires go to
the third, fourth and fifth pins from the top on the left. The names GND, GP2
and GP3 are also printed by the pins on the Pico's underside.

No wire ever goes to the Pico's 3V3, 3V3_EN, VSYS or VBUS pins (the top pins
on the right side).

The Flipper's pins. The pin numbers and the labels are from Flipper's
documentation (its GPIO pinout diagram); with "SWC SWD Pins" set to `10,12`
the app uses pins 10 and 12 for the clock and data (the app's source,
`dap_link.c` and `dap_link.h`):

| Signal | Label next to the socket | Flipper header pin |
| --- | --- | --- |
| SWCLK | `SWC` | 10 |
| GND | `GND` | 11 |
| SWDIO | `SIO` | 12 |
| Reset output | `A4` | 4: leave it unconnected |

To find the pins: the header is the single row of 18 sockets. Flipper's
pinout diagram numbers them 1 to 18 and labels them `5V` (1), `A7`, `A6`,
`A4`, `B3`, `B2`, `C3`, `GND` (8), `3V3` (9), `SWC` (10), `GND` (11), `SIO`
(12), `TX`, `RX`, `C1`, `C0`, `1W`, `GND` (18). Go by the labels printed on
your own Flipper beside the sockets. **STOP** if they are not there, or if
the three sockets you mean to use are not labelled `SWC`, `GND` and `SIO`,
side by side in that order. The three wires go to those three. Count them as
a second check, from both ends of the header: from the end with `5V`, the
sockets are the 10th (`SWC`), 11th (`GND`) and 12th (`SIO`); from the end
with the last `GND` (pin 18), they are the 9th (`SWC`), 8th (`GND`) and 7th
(`SIO`). If the label and the count disagree, trust neither: **STOP**. Take
care at the first wire: the socket right before `SWC` is `3V3` (pin 9), and it
never gets a wire. Pins 8, 11 and 18 are all ground; step 5 uses pins 18
and 9 for two voltage readings, with the Flipper on and then off.

No wire ever goes to the Flipper's pin 1 (`5V`) or pin 9 (`3V3`). What they
carry, from Flipper's documentation:

- Pin 9 is the Flipper's own 3.3 V supply, and its output is on by default.
  Treat it as carrying 3.3 V whenever the Flipper is on, with the cable in or
  not: the battery is enough. The documents do not say it is off when the
  Flipper is off, which is why step 5 measures it.
- Pin 1 carries 5 V whenever the Flipper's USB cable is in (it comes straight
  from the cable). On battery alone it is off, unless "5V on GPIO" is
  switched on.

So during the read, with the cable in, pin 1 carries 5 V right beside pin 2.
That is why the wires go to 10, 11 and 12 and not to the app's default pins
`2,3`: from 10, a one-socket slip meets pin 9 (3.3 V) or pin 11 (ground), not
5 V. Even that is a fault: the wires only ever go into the header with the
Flipper off (step 5).

**The order of power for a Flipper** (a Pico has no such rule). A
switched-on Flipper is wired to the Base only while the Base is powered, that
is, plugged into the computer. Switching on: the Base first, then the
Flipper, then its cable, then the app (step 6). Switching off: the Flipper
first (Back out of the app, cable out, Power OFF, the screen dark), and only
then the Base (the STOP routine, steps 7 to 9). Every step below follows it.
While a switched-on Flipper is wired to the Base, the computer stays on and
awake, because it powers the Base: if it sleeps or goes off, the Base loses
its power under a Flipper that is on. If the computer has to sleep or go
off, switch the Flipper off first (the switching-off order above). If the
computer sleeps or goes off anyway, that is a STOP: start the STOP routine
in "Read this first" at once.
The reason: if a wire ever sat in the wrong socket, pin 9's 3.3 V supply
would meet the Base's chip. With the Base powered that is a 3.3 V level on a
chip that runs at 3.3 V. With the Base unplugged it would be a supply pushed
into an unpowered chip.

Two states are accepted:

- The Flipper on, the app not yet talking to the Base. Pins 10 and 12 are
  then either analog (the official firmware's state when its debug flag is
  not set) or the Flipper's debug port, with a pull-up on SWDIO and a
  pull-down on SWCLK (when the flag is set, and after the app is left with the
  pins on `10,12`). Neither drives anything. The app itself does not touch
  pins 10 and 12 until OpenOCD connects (sources, below).
- The Flipper off, wired to a powered Base (in step 6 between the Base and
  the Flipper's switch-on, in step 7 when a frozen Lighting has the Base
  plugged back in, and at the end of step 8). The Base's debug lines then
  meet the pins of an off Flipper. The vendor firmware keeps the chip's
  debug pins in their reset function (`[vendor-behaviour]`,
  [base.md](../hardware/base.md), "The debug pins"), and by how SWD works the
  chip answers only when a probe sends something. Nuvoton recommends 100 kΩ
  pull-ups on those pins ([m032.md](../hardware/m032.md), "Debug pins").
  Whether this Base fits them, and whether the chip has any of its own on
  those pins, is not known. Any such path is expected to be weak, which is
  why this state is accepted. It has not been measured.

## 3. Unplug the Base and open it

Handling the board, here and in every later step: before you touch it, touch
a grounded metal object (a radiator pipe, or the bare metal of a plugged-in
computer case) to discharge static from your body. Hold the board by its
edges, and lay it on a dry, non-metal surface.

Do:

- Unplug the Base's USB cable. Take the Modules off.
- Open the case your own way. Photograph each stage, and keep the photos in
  `$BACKUP/photos/`.
- Photograph both sides of the board, whole and close up, so that the
  printing on the chips can be read.

You should see the board, with the M032 chip: a square package with 12 pins
on each side, 48 in all.

**STOP** if any part needs force to come apart, or anything is damaged or
comes loose.

## 4. Find SWD1, check its pads and measure the supply

The Base has a debug header labelled `SWD1`: five plated holes in a row
beside the chip, 2.54 mm apart. This procedure calls them pads. One has a
square pad; that is hole 1, and the others count away from it. The holes
have no names printed beside them.

`[board]` On one Base (board marked `10-M0064-C0-2.1`), each hole was traced
with a continuity meter on 2026-12-13:

| Hole | Pad | Reaches |
| --- | --- | --- |
| 1 (square) | VCC, 3.3 V | the 3.3 V regulator's tab |
| 2 | SWDIO | chip pin 25 |
| 3 | SWDCLK | chip pin 26 |
| 4 | NRST | chip pin 24 |
| 5 | GND | the metal shell of a USB-C socket |

**Holes 4 and 5 are not in the order other notes give.** A public project's
notes (`cooltek-sdk-probe`, its MasterHUB `m0064` recovery notes) list the
five as VCC, SWDIO, SWDCLK, GND, NRST. On the board above the last two are
the other way round: a ground wire placed by that list lands on reset, and
holds the chip in reset. Another board revision may differ again, so this
step checks your own board before anything is soldered, and then checks its
supply voltage.

**4a. Find the pads and check where they go.** The Base stays unplugged.

1. Find the pads labelled `SWD1`. Photograph them close up. Find the square
   pad and count the holes 1 to 5 from it.
2. Find pin 1 of the M032: the pin nearest the small round dent on the chip's
   top, at a corner. Turn the board so that corner is at the top left. Pins
   are numbered anticlockwise: 1 to 12 down the left side, 13 to 24 along the
   bottom from left to right, 25 to 36 up the right side from bottom to top,
   37 to 48 along the top from right to left. So pin 24 is the rightmost pin
   of the bottom row, pins 25 and 26 are the two lowest pins of the right
   side, pin 37 is the rightmost pin of the top row, and pin 39 is the third
   pin from the right on the top row.
3. Set the multimeter to continuity. Touch one probe to the pad and the other
   to the foot of the chip pin, one pin at a time. The pins are 0.5 mm apart:
   if the tip touches two pins at once, the result means nothing.

| Pad | Expected hole | Other probe on | Pin function ([m032.md](../hardware/m032.md), "Debug pins") |
| --- | --- | --- | --- |
| SWDIO | 2 | chip pin 25 | ICE_DAT |
| SWDCLK | 3 | chip pin 26 | ICE_CLK |
| NRST | 4 | chip pin 24 | nRESET |
| VCC | 1 | chip pin 39 | VDD |
| GND | 5 | chip pin 37 | VSS (ground) |

You should hear a beep for each of the five, at the hole the table expects.
Write in `$BACKUP/NOTES.md` which hole beeped with which pin: from here on,
"the SWDIO pad" means the hole that beeped with pin 25 on your board, and so
on for the others. A beep between the GND pad and the metal shell of the
Base's USB connector is also likely (it was there on the board above); write
down whether there is one, but it is only for the record, not a check.

**STOP** if there is no `SWD1`, it does not have these five pads, any of the
five checks in the table does not beep, or a pin beeps at a different hole
from the one the table expects. A different order is a different board:
write down what you found, and wire nothing by this table.

**4b. Measure the supply voltage.** The Pico's pins take at most 3.3 V, so if
the Base runs its chip at 5 V, wiring the two together could damage the Pico
and the Base. The same holds for the Flipper: Flipper's documentation says
its processor's pins are made for 3.3 V, and that a pin is 5 V tolerant only
while it is set as an input, not as an output. The DAP Link app sets the clock
and data pins as outputs, at least at times.

1. Lay the board where nothing metal can touch it. Nothing is attached to the
   pads. Plug the Base into the computer by its own USB cable.
2. Set the multimeter to DC volts (the 20 V range if it asks). Hold the black
   probe on the GND pad first, then the red probe on the VCC pad. Keep each
   tip on its own pad. Steady your probe hand: rest the heel of it on the
   table. If a tip slips, or touches a second pad or anything beside its pad,
   unplug the Base before doing anything else. Write it in
   `$BACKUP/NOTES.md`, then start again from item 1. When you plug the Base
   back in, its Lighting should come on as usual; **STOP** if it does not.
3. Read the voltage. Then unplug the Base again, before anything is soldered.

You should see between 3.0 V and 3.6 V (about 3.3 V). Write the reading in
`$BACKUP/NOTES.md`.

**STOP** for any other reading, 5 V in particular: do not connect the Pico
or the Flipper.
What to use instead (a level shifter or a different probe) is a decision for
later, not something to work around now.

## 5. Solder three wires and connect the probe

First read the section "The debug pins" in [base.md](../hardware/base.md).
`[vendor-behaviour]` It says the vendor's application never moves the chip's
debug pins to another function. **STOP** if it now says they are moved:
attaching would then need the reset line and a separately reviewed command
file.

Keep the Base and the Pico unplugged for all of this step: solder only while
both are unplugged. With a Flipper, the wires stay out of its header until
item 3. A wire only ever goes into the Flipper's header, or comes out of it,
while the Flipper is switched off and its cable is out: its pin 9 carries
3.3 V whenever it is on, cable or not, and its pin 1 carries 5 V whenever the
cable is in (the note at the end of step 2). Item 3 first reads pin 9 with
the Flipper on, then switches it off and proves it is off. It then stays
off, with its cable out, until step 6.

How to check for shorts, both times it is asked below: set the multimeter to
continuity and touch the probes to two pads at a time. A continuous beep is a
short. A beep that is short and stops at once is a capacitor charging; it is
expected between VCC and GND and between NRST and GND, and is not a short.

Do:

1. Solder one wire each to the SWDIO, SWDCLK and GND pads: holes 2, 3 and 5,
   as step 4a proved them on your board. Use a fine tip and
   a little flux, and touch each pad for a second or two at most: an
   overheated pad lifts off the board. **Leave VCC and NRST unconnected**
   (holes 1 and 4; hole 4 sits between two holes that get a wire). The
   Base takes its power from its own USB cable and the Pico from its own;
   joining the two supplies can damage both.
2. Check for shorts, with nothing connected to the free ends of the wires:
   between each pair of the five SWD1 pads, and between each soldered pad and
   every part or pad within touching distance of it.
3. Connect the free ends to the Pico (the table and the pin-finding note at
   the end of step 2): SWDCLK to GP2 (pin 4), SWDIO to GP3 (pin 5), GND to GND
   (pin 3). Nothing goes to the Pico's 3V3, 3V3_EN, VSYS or VBUS pins.

   A Flipper instead, in this order. It starts switched off, with its cable
   out. If it is already off (screen dark), leave it off, and unplug its cable
   if it is in. Otherwise switch it off now (press Back until its own menu,
   unplug its cable, then Main Menu, Settings, Power, Power OFF, confirm with
   Right; the screen goes dark).

   1. Mark the wires. With the free ends not yet in anything, find which free
      end belongs to which pad: touch one meter probe (continuity) to a pad
      and the other to the metal of a free end. One wire beeps for each pad,
      and only one. Put a tape flag on each wire naming its pad (`CLK`,
      `DIO`, `GND`). **STOP** if a pad beeps with none, or with two.
   2. Read pin 9 with the Flipper on. Nothing is connected to the Flipper,
      and its cable is out. A spare male pin end in a socket can serve as a
      touch point for the meter. If you use them, push one gently into
      socket 18 (`GND`, the last socket) and one into socket 9 (`3V3`) now,
      while the Flipper is still off, joined to nothing. Nothing else is in
      the header. Never force anything into a socket. Then switch the Flipper
      on (press and hold Back for three seconds). Set the multimeter to DC
      volts (the 20 V range if it asks), not continuity: look at the dial
      before the probes go anywhere. Put the black probe on the metal of
      socket 18 first, then the red probe on the metal of socket 9 (or on the
      pin ends in them). The two are at opposite ends of the header, so the
      two tips cannot touch each other. Steady your probe hand: rest the heel
      of it on the table. Keep each tip in its own socket. If a tip slips or
      touches a second socket, take both probes away and start the reading
      again. You should see 3.0 to 3.6 V. That shows the meter, its setting
      and the contact work. **STOP** for any other reading.
   3. Switch the Flipper off. Press Back until it shows its own menu, then
      choose Main Menu, Settings, Power, Power OFF and confirm with Right
      (Flipper's documentation). Do not hold Back afterwards: holding it for
      three seconds switches the Flipper on. The screen should be dark.
      Flipper's documentation does not say what an off Flipper looks like, so
      the next reading is the proof. Now read the same two sockets again, with
      the same probes in the same places and the same care. You should see
      between -0.1 V and +0.1 V. **STOP** for any other reading: do not put
      a wire in, do not measure again to see whether it goes away, and do
      not switch the Flipper off a second time to see. (The two readings are
      two states of the Flipper, not a retry.) Flipper's documentation does
      not say that a Flipper that is off has no voltage on pin 9; this
      reading is what shows it for yours. (The official firmware's power-off
      switches the 3.3 V output on, and then asks the charger chip to
      disconnect the battery. With the cable out that should leave nothing
      powered. With the cable in, the Flipper may stay powered from the
      cable, and pin 9 on. That is why the cable must be out.) If you used
      spare pin ends, take them out now, with the Flipper still off.
   4. Now push the male pin ends gently into the sockets: SWDCLK (`CLK`) to
      pin 10 (`SWC`), GND to pin 11 (`GND`), SWDIO (`DIO`) to pin 12 (`SIO`)
      (the Flipper's table and the pin-finding note at the end of step 2).
      Nothing goes to pin 1 (`5V`), pin 9 (`3V3`) or any other socket.
   5. Check the sockets twice, with the Flipper still off. First pass, one
      wire at a time: read its tape flag, read the label beside the socket it
      is in (`SWC` for `CLK`, `GND` for `GND`, `SIO` for `DIO`), and count the
      socket from the `5V` end (10th, 11th, 12th) and from the end with the
      last `GND` (9th, 8th, 7th). Sockets 1 and 9, and every socket but
      those three, must be empty. Then put the Flipper down, look away for a
      moment, and do the whole pass again from the start. If a label or a
      count disagrees at any point, the Flipper is off, so take that wire
      out; then **STOP**.
4. Check for shorts again, now with the Pico connected and still unplugged:
   between each pair of the three soldered pads (SWDIO, SWDCLK, GND). The
   Pico's pins have protection diodes inside, so the meter may now show a
   faint or unsteady reading, or chirp now and then. That is not a short.
   Only a continuous beep is.

   A Flipper: do the same between the three pads, with the Flipper connected,
   switched off and its cable out. Its pins may show the same faint
   readings; only a continuous beep is a short. Do not probe the Flipper's
   sockets here.
5. Cover the joints with Kapton tape. Tape the wires to the board or case so
   that a pull on a wire lands on the tape, not on the pads.

**STOP** if either check finds a continuous beep between two different pads,
a pad lifts, or a solder bridge will not come off. A Flipper adds the **STOP**
conditions inside item 3. If you STOP with the wires in its header, they come
out only with the Flipper switched off and its cable out. If you STOP in item
3 with spare pin ends in the header, take them out once the Flipper is off
(screen dark) and its cable is out, unless you STOPped at the second reading
of item 3: then leave them in, and say so in `NOTES.md`.

## 6. Power the probe and the Base

A Pico, in this order:

1. Plug the Pico into the computer.
2. Plug the Base into the computer with its own USB cable.

A Flipper, in this order (the order of power, end of step 2: the Base must be
powered before a switched-on Flipper is wired to it):

1. Plug the Base into the computer with its own USB cable. Wait until its
   Lighting is on. If it does not light up, **STOP** now, with the Flipper
   still off.
2. Switch the Flipper on (press and hold Back for three seconds, Flipper's
   documentation), plug its cable into the computer, start the app (item 2 of
   "2a and 2b for a Flipper Zero") and set the pins to `10,12` (item 3
   there). The wires are already in its header from step 5, and pin 9
   (`3V3`), now live, has no wire.

You should see the Base start as usual, with its Lighting on. `[usb]` The
Base's USB id is `2516:01f6`. Both of these print one line:

```
lsusb -d 2516:01f6
lsusb -d 2e8a:000c
```

For a Flipper, the second line is this one, which prints one path ending in
`/product` (`lsusb -d 0483:5740` would print a line with the app and without
it, so it proves nothing):

```
grep -l -x 'Combined VCP and CMSIS-DAP Adapter' /sys/bus/usb/devices/*/product
```

**STOP** if the Base does not light up or is not listed. If anything gets
warm or smells:

- A Pico: unplug both at once, then **STOP**.
- A Flipper: unplug both cables at once, the Base's and the Flipper's, then
  **STOP**. This is the one case where the Base comes out while the Flipper
  is on. The Base stays unplugged from then on, whatever the STOP routine
  says next. Go through item 1 of "Read this first" at once, to switch the
  Flipper off; its wires then stay where they are until item 3 there.

## 7. Read the flash

Do:

1. Close any program that drives the MasterHub: Cooler Master's own app, or
   any open-source driver or service. Leave it closed until the end of step 8,
   which says when to start it again.
2. A Flipper only: look at its screen now, right before the read, because the
   app forgets the pin setting whenever it restarts. On the DAP Link screen
   press Left (Config). The list reopens on the line last selected, so press
   Up until `SWC SWD Pins`, the first line, is the selected one (Right
   changes whichever line is selected). It must say `10,12`. If it says
   `2,3`, the setting was lost: press Right until it says `10,12` (item 3 of
   "2a and 2b for a Flipper Zero"), and look at the line again.
   Then press Back once, to the DAP Link screen, and no further. **STOP** if
   the line will not say `10,12`, or if the Flipper shows anything but the
   DAP Link app.
3. Run:

```
tools/probe/read-m032.sh "$BACKUP/reads"
```

You should see:

- `ok: ... is on the allow list` and a `probe:` line (`Raspberry Pi Pico
  (debugprobe)` or `Flipper Zero (DAP Link app)`, then `at` and the device).
- Two reads, each with OpenOCD lines including `SWD DPIDR 0x0bb11477`, a line
  saying the target halted due to `debug-request`,
  `dumped 131072 bytes`, `dumped 4096 bytes` and `shutdown command invoked`.
- The Base's Lighting freezes while each read runs and moves again after.
- At the end, `read-m032: both reads done:` and a listing with `aprom.bin`
  (131072 bytes) and `ldrom.bin` (4096 bytes) in both `read1` and `read2`.

If the Lighting does not move again once the script has ended:

- A Pico: unplug the Base, wait five seconds and plug it back in.
- A Flipper: first switch it off (press Back until its own menu, unplug its
  cable, then Main Menu, Settings, Power, Power OFF, confirm with Right; the
  screen goes dark). Only then unplug the Base, wait five seconds and plug it
  back in. The wires stay in its header. (A frozen Lighting can mean the app's
  pins are still driving the chip's debug lines: leaving the app releases
  them, and unplugging its cable does not; [tool-review.md](tool-review.md),
  "The probe itself".)

What the endings mean:

The script's last line starts with `read-m032:`. Then:

| Exit | Last line says | What to do |
| --- | --- | --- |
| 0 | `next: mh-backup verify-m032`, after `both reads done` and the listing | Go to step 8. |
| 4 | `STOP: OpenOCD failed in read 1` (or 2) | **STOP.** Do not run it again. If `read1.log` says `Error connecting DP` or `cannot read IDR`, the probe could not attach to the chip. If it shows `dumped 131072 bytes` and then an error, the loader region could not be read. Both are decisions for later ("Needs a decision", below). With a Flipper, write in `NOTES.md` what its `SWC SWD Pins` line said when the run started; if it did not say `10,12`, that explains the failure, but it is still a **STOP**. The script's own message sends you to the STOP routine if the Lighting stays frozen: with a Flipper, that routine switches the Flipper off before the Base is unplugged. |
| 3 | `STOP: no debug probe found`, or `no access` | Nothing reached the Base. Unplug the Pico and plug it back in (for "no access", do step 2c), then run the same command again. A Flipper: the app is not running or the computer does not see it; press Back until its own menu, start the app again, set `10,12`, check it with the `grep` line (step 6) and, for "no access", do step 2c; then run the same command again. If it ends the same way twice, **STOP**. |
| 2 | `STOP: mh-backup check-cfg refused`, or `last command is not` | **STOP.** Either the command file has changed since it was reviewed, or cargo could not build or run `mh-backup` (cargo's error is then above the last line). |
| 1 | a message | The image is missing: step 2d, then run again. The folder already holds reads: **STOP**, you have run this before. |

## 8. Check the backup

Judge the two reads:

```
LOADER_CRC=$(jq -r .loader.crc "$BACKUP/pre-open.json")
cargo run --quiet --locked -p mh-backup -- verify-m032 \
  --read1 "$BACKUP/reads/read1" --read2 "$BACKUP/reads/read2" \
  --vendor-image "$BACKUP/vendor-application.bin" \
  --serial "$SERIAL" --loader-crc "$LOADER_CRC" \
  --out "$BACKUP/flash"
echo "exit $?"
```

If step 1's `loader` was `null`, leave out `--loader-crc "$LOADER_CRC"`.

| Exit | Meaning | What to do |
| --- | --- | --- |
| 0, no `WARNING` line | Both reads agree, are not blank, start with the vendor application, hold the serial after it, and the loader starts like code and is not a copy of the application. `$BACKUP/flash/` now holds `aprom.bin`, `ldrom.bin` and `MANIFEST.json`. | Record the tools (below). Then carry on. |
| 0, with `WARNING: loader checksum differs` | The backup is written, but the CRC32 of the 4 KB loader read does not match the checksum the Base reported in step 1. That may mean only that the Base's checksum covers less than the whole 4 KB (the loader's own length, say); it may also mean the loader read is wrong. Nobody knows which yet. | Record the tools (below). Then **STOP** and report. Do not ignore it, and do not change or delete anything. |
| 1, the message says the reads are the same | One read was given as both `--read1` and `--read2` (the same folder, or the same file twice), or `--vendor-image` is the same file as one of the reads. Nothing was written. | Check that the command says `read1` once and `read2` once, as above, and run it again. |
| 1, the message says `--out` is not empty | `$BACKUP/flash/` already holds files: this check has passed before. Nothing was written. | **STOP.** |
| 1, any other message | The command line is wrong, for example a typo. Or a file could not be read or written: the message then starts with `cannot`. A write that fails partway is undone, but that cannot be promised. | Look in the output folder: `ls -A "$BACKUP/flash"`. If it lists anything, **STOP**. If it lists nothing (or says there is no such folder), compare the command with the block above and run it again. If the same message comes back, **STOP**. |
| 3 | A file is missing or empty: a read did not finish. | **STOP.** |
| 9 | A file is not the size of its flash region (`aprom.bin` 131072 bytes, `ldrom.bin` 4096): a read stopped partway or read too much. | **STOP.** |
| 4 | The two reads differ. | Reseat and repeat once (below). If it is 4 again, **STOP**. |
| 5 | A read is blank: all `ff` or all `00`. The chip is probably read-locked. | **STOP.** Nothing further is attempted: no other tool, no unlock, no erase. |
| 6 | `aprom.bin` does not start with the vendor application, byte for byte. The message ends with the offset of the first byte that differs. | **STOP.** If that offset is below `0x200` (`0x0` to `0x1ff`), see "Needs a decision". |
| 7 | The serial is not in `aprom.bin` after the vendor application. | **STOP.** |
| 8 | `ldrom.bin` does not start like code (a plausible vector table). The loader may not be readable this way. | **STOP.** A decision for later ("Needs a decision"). |
| 10 | `ldrom.bin` is an exact copy of the first 4096 bytes of `aprom.bin`: the read of the loader region returned the application again, so the probe did not reach the loader flash. | **STOP.** A decision for later, like a blank loader ("Needs a decision"). |
| anything else | The checker did not run (for example, it failed to build). | **STOP.** |

**Record the tools** (exit 0 only, with or without the warning). This writes
into `NOTES.md` which version of this repo and which OpenOCD image made the
backup, and any local changes to this repo's files:

```
{
  echo "repo commit: $(git -C "$REPO" rev-parse HEAD)"
  echo "OpenOCD image id: $(podman image inspect --format '{{.Id}}' localhost/masterhub-openocd:0.12.0-3b2)"
  echo "local changes (git status --short), until the end line:"
  git -C "$REPO" status --short
  echo "end of local changes"
} | tee -a "$BACKUP/NOTES.md"
```

You should see what it wrote: the commit is 40 characters long, the image id
64. Any line between `local changes` and `end of local changes` is a
file of this repo that differs from the commit; on an unchanged clone there
is none. **STOP** if the commit or the image id is empty after the colon.

To reseat and repeat (exit 4 only, once):

- A Pico: unplug the Base and the Pico. Look at each solder joint, and push
  each connection at the Pico firmly home. If a joint needs the iron, that is
  step 5 again, both short checks included. Do step 6 again.
- A Flipper: if it is already off (screen dark), leave it off. Otherwise
  first switch it off (press Back until its own menu, unplug its cable, then
  Main Menu, Settings, Power, Power OFF, confirm with Right; the screen goes
  dark). Only then unplug the Base. Wires are only ever pushed into or out of
  its header with it off. Look at each solder joint, and push each connection
  at the Flipper's header firmly home. After any push at the
  header, do the two-pass socket check again (step 5, item 3, part 5), with
  the Flipper still off. If a joint needs the iron, take the wires out of the
  header first, and that is step 5 again, both short checks included and all
  of item 3's checks too, the two voltage readings with them. Do step 6 again,
  in the Flipper's order (it switches the Flipper on and starts the app again,
  so set `10,12` again).

Run step 7 with a new folder,
`tools/probe/read-m032.sh "$BACKUP/reads-2"`, then this step with `reads-2` in
place of `reads`.

When this step is done, whatever it showed:

- A Pico: unplug the Base, wait five seconds and plug it back in, even if its
  Lighting looks normal.
- A Flipper: if it is already off (screen dark), leave it off. Otherwise
  first switch it off (press Back until its own menu, unplug its cable, then
  Main Menu, Settings, Power, Power OFF, confirm with Right; the screen goes
  dark). Only then unplug the Base, wait five seconds and plug it back in,
  even if its Lighting looks normal. The Flipper stays off, with its wires in
  its header, while the Base is plugged back in.

That clears the debug setting the probe left on the chip, which stays until
the chip loses power. Then start again the program that drives the
MasterHub, if you closed one in step 7.

The configuration words (CONFIG0 to CONFIG2) are not in this backup: see
"Needs a decision".

## 9. Wires and case

Before you touch the wires or pick up the iron:

- A Pico: unplug the Pico, then the Base.
- A Flipper: if it is already off (screen dark), leave it off and do not
  hold Back. Otherwise press Back until it shows its own menu (that
  releases its pins), unplug its cable, and switch it off (Main Menu,
  Settings, Power, Power OFF, confirm with Right; the screen goes dark). Then
  unplug the Base. Only then take the three wires out of its header.

Then either:

- leave the three wires on the pads (the next stage uses them): take their
  free ends off the Pico (a Flipper's are already out of its header), and
  insulate each free end on its own with tape or heat-shrink, so that no end
  can touch another or anything on the board.
  Keep the joints under Kapton tape and the wires taped down so that a pull
  lands on the tape; or
- unsolder them (the soldering notes in step 5 apply), and check for shorts
  between the five pads as in step 5.

Reassemble the case, or leave it open. Your choice.

## 10. Write down what the board shows

From the board and your photos, add `[board]` lines to
[base.md](../hardware/base.md), and offer the change to this repo (or describe
what you found in an issue, so that someone else can add them):

- The chip's marking, in "The chip".
- In the Pins table's `[board]` column: which SWD1 pad reached pins 24, 25 and
  26 (step 4a).
- The supply voltage you measured in step 4b, in "The debug pins".
- The number of LEDs on the board, in "The LED strip".
- The marking on the tilt sensor, a small square part, in "The tilt sensor".
- Whether there is a crystal (a metal can or a small rectangular part with a
  frequency printed on it) by chip pins 13 and 14, in "The clock". "None" is
  an answer.

## Where everything goes

In your private backup folder, `$BACKUP` (the folder you chose under "Before
you start", then `base-` and your serial inside it, from step 1d):

| Path | From |
| --- | --- |
| `pre-open.json` | step 1 |
| `vendor-application.bin` | step 1e |
| `photos/` | steps 3, 4 and 10 |
| `reads/read1/`, `reads/read2/`, `reads/read1.log`, `reads/read2.log` | step 7 |
| `flash/aprom.bin`, `flash/ldrom.bin`, `flash/MANIFEST.json` | step 8 |
| `NOTES.md` | the voltage from step 4b, the tools from step 8, anything you saw, and every STOP |

## Needs a decision

These are not done here, on purpose. Each needs a separate decision, and its
own reviewed tooling if the answer is yes.

- **The configuration words, CONFIG0 to CONFIG2.** They say where the chip
  boots from, whether its flash is locked and whether the debug port is on.
  Nuvoton's manual places them only in the flash controller's address map; it
  does not say a plain read reaches them. Reading them through the flash
  controller takes register writes first, so the read here leaves them out.
- **The loader, if it cannot be read.** A read error in step 7, exit 3, 5 or
  9 on `ldrom.bin`, or exit 8 or 10 in step 8: the manual maps the loader for
  a plain read only in some boot modes.
- **A loader checksum warning** (step 8). It may only mean that the Base's
  checksum covers less than the whole 4 KB; settling that needs the loader's
  length, which is not known yet.
- **A supply outside 3.0 to 3.6 V** (step 4b). Neither the Pico nor the
  Flipper can be wired to it directly; a level shifter or a different probe
  is the choice to make.
- **The probe cannot attach** (step 7, `Error connecting DP`). The chip's
  ICELOCK setting can turn the debug port off. Attaching while holding the
  reset line is a different command file with its own review.
- **A blank read** (exit 5). The chip is probably locked. There is no
  read-only way past that.
- **The application differs near its start** (step 8, exit 6, with the first
  difference below offset `0x200`). The chip can map its first 512 bytes to
  another page (vector remapping; [tool-review.md](tool-review.md),
  question 5). A plain read of address 0 then shows that page, not the
  start of the application. This is a stop and a decision, not a sign that
  the Base is faulty.
- **SPROM**, the chip's 512-byte security region at 0x0020_0000
  ([m032.md](../hardware/m032.md)), is not read either: this procedure does
  not include it and `mh-backup` has no place for it yet.

## The two probes

Both are accepted, and `read-m032.sh` takes exactly one: it stops, and reads
nothing, if it finds none or more than one. The Pico setup has already read a
Base (the public project above). The Flipper setup has not yet been run on a
real Base: so far it has only passed the dry run in 2f (2026-12-10, OpenOCD
found the probe and, with nothing wired, no chip), which is why that step is
there. Choose one probe before step 2 and stay with it. Changing probe after
a **STOP** is "another tool" in the sense of "Read this first": ask before you
do it.

The Flipper's DAP Link app also bridges a serial port to two of the Flipper's
pins (pins 15 and 16 by default). It could read the Base's log later
(`[vendor-behaviour]` the vendor firmware writes a text log on one of the
chip's pins; [base.md](../hardware/base.md), "Inputs"). Nothing is wired to
those pins here.

## Sources

- Raspberry Pi debugprobe v2.3.1: <https://github.com/raspberrypi/debugprobe>,
  tag `debugprobe-v2.3.1`. The firmware files, their names and the BOOTSEL
  copy: its README and release page. The pins: `include/board_pico_config.h`
  (`PROBE_PIN_SWCLK` 2, `PROBE_PIN_SWDIO` 3, `PROBE_PIN_RESET` 1). The USB id
  `2e8a:000c`: `src/usb_descriptors.c`.
- The Flipper Zero's DAP Link app, version 1.4:
  <https://github.com/flipperdevices/flipperzero-good-faps>, folder `dap_link`,
  commit `6b838dc6ac03a6675048957063a35a7ed4f41f20` (2026-11-27). The USB id
  `0483:5740` and the product string `Combined VCP and CMSIS-DAP Adapter`:
  `usb/dap_v2_usb.c`. The pin choice `2,3` or `10,12`, that it starts at `2,3`
  every time, what the pins do when the app is left, and the refusal to start
  while another program holds the Flipper: `dap_link.c`, `dap_link.h` and
  `gui/scenes/dap_scene_config.c`. The pins the app drives and their idle
  states: `dap_config.h`. The pinout screen: `gui/scenes/dap_scene_help.c`.
  The top line of the main screen: `gui/views/dap_main_view.c`. This is a
  third party's open source, read 2026-12-09. Flipper's public catalog
  (<https://catalog.flipperzero.one/api/v0/application/dap_link>, seen
  2026-12-09) lists DAP Link at version 1.4, category GPIO, built from that
  repo's `dap_link` folder. The commit it builds from is in the catalog's own
  repository, `flipperdevices/flipper-application-catalog`,
  `applications/GPIO/dap_link/manifest.yml` (`commit_sha`):
  `55328b486971e49078a955a7c086e4463fa6843b`. Its `dap_link` folder is
  identical to the one at the commit above (same git tree). The build the
  catalog serves was not compared with that source.
- Flipper's documentation, read 2026-12-09: "Power",
  <https://docs.flipper.net/zero/basics/power> (switching off: Main Menu,
  Settings, Power, Power OFF, confirm with Right; switching on: hold Back for
  three seconds; it says nothing about the pins of an off Flipper). The
  official firmware, <https://github.com/flipperdevices/flipperzero-firmware>,
  commit `b5c0f5945306c3852e3d9003c35bbc7d2a6b9242` (2026-12-04),
  `targets/f7/furi_hal/furi_hal_power.c` (`furi_hal_power_off`: external 3.3 V
  on, then charger power-off) and `lib/drivers/bq25896.c` (`bq25896_poweroff`
  sets the charger's battery-disconnect bit; what that bit does is from the
  name only, the charger's datasheet was not read). The idle state of pins 10
  and 12: `targets/f7/furi_hal/furi_hal_rtc.c` (lines 196 to 200),
  `targets/f7/furi_hal/furi_hal_debug.c` (lines 11 to 26 and 28 to 37) and
  `targets/f7/furi_hal/furi_hal_resources.c` (PA13 SWDIO, PA14 SWCLK). "GPIO &
  modules", <https://docs.flipper.net/zero/gpio-and-modules> (and its pinout
  diagram with the labels `SWC`, `GND`, `SIO`; pin 9 on by default; pin 1 from
  the USB cable or, on battery, only with "5V on GPIO"; 3.3 V pins, 5 V
  tolerant only as inputs) and "Apps", <https://docs.flipper.net/zero/apps>
  (installing from the catalog with the mobile app or Flipper Lab,
  <https://lab.flipper.net>; it mentions no checksums). That a Flipper without
  the app also has the id `0483:5740`: the qFlipper udev rule
  (`setup_rules.sh` in Debian's `qflipper` package). The reboot of a Flipper
  that does not answer (hold Left and Back for 5 seconds; Back for 30 seconds
  is the hard reboot, used only in item 1(c) of the STOP routine, "Read this
  first"):
  <https://docs.flipper.net/zero/basics/reboot>. Where an app's version shows:
  <https://docs.flipper.net/zero/apps>.
- The chip's pins, memory map and protection settings:
  [m032.md](../hardware/m032.md), from Nuvoton's manual.
- What the vendor application does with the debug pins:
  [base.md](../hardware/base.md), "The debug pins".
- The `SWD1` header and its five pads: `[board]`, traced by continuity on
  one Base (step 4). The public project `cooltek-sdk-probe`,
  `docs/MasterHUB/modules/m0064/recovery.md` (read 2026-12-09), was the lead;
  its order has GND and NRST the other way round from that board.
- The update file's layout and the checksum the Base reports:
  `[vendor-behaviour]`, in `tools/mh-backup/src/update_file.rs` and
  [tools/base-info/README.md](../../tools/base-info/README.md). The update
  server's answer for the Base (its version and the file's path):
  `[vendor-app]`, seen 2026-12-09.
