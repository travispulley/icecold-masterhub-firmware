#!/usr/bin/env python3
# /// script
# requires-python = ">=3.8"
# dependencies = []
# ///
"""Read what a Cooler Master MasterHub Base says about itself, and print it as JSON.

    uv run tools/base-info/base-info.py                 (JSON on standard output)
    uv run tools/base-info/base-info.py --self-test     (no device is opened)

The JSON holds the Base's serial: keep it out of any repo you publish. It
needs nothing beyond Python's standard library, so plain `python3` runs it
too. It finds the Base (USB id 2516:01f6 [usb], and nothing else) among the
hidraw devices, and asks it for its ten feature reports, 2d to 36: one HID
feature GET each. That GET is the only request this script knows how to send,
and that is what keeps it read-only (the node is also opened read-only, but
the kernel would let a feature request through either way). These GETs are
plain reads on this firmware family [vendor-behaviour].

Output:

    loader, application, backup   from 2d, 2e, 2f: {"crc": 8 hex digits,
                                  "version": the 11-character version}, or null.
                                  "crc" is the 4 checksum bytes read as a
                                  little-endian number, the form in which
                                  `mh-backup vendor-image` prints a CRC32.
    serial                        from 30, or null.
    raw                           report id -> the reply, in hex (64 digits for
                                  a full 32-byte reply).
    errors                        report id -> why that id has no reply in raw:
                                  the GET failed, or the reply was empty, too
                                  short, or for another id. Such a reply is not
                                  decoded.

Close any other program that drives the MasterHub before running this. See
README.md beside this file for access without root.
"""

from __future__ import annotations

import argparse
import errno
import json
import os
import re
import sys
from pathlib import Path

VENDOR_ID = 0x2516
PRODUCT_ID = 0x01F6  # the Base; there is deliberately no way to ask for another
REPORT_IDS = list(range(0x2D, 0x37))  # 2d .. 36
REPORT_LEN = 32
FIRMWARE = {0x2D: "loader", 0x2E: "application", 0x2F: "backup"}
SERIAL = 0x30
# The shortest reply that can be decoded: id, length, 4 checksum bytes and the
# 11-character version; id, length and the serial.
MIN_LEN = {0x2D: 17, 0x2E: 17, 0x2F: 17, 0x30: 2}

# HIDIOCGFEATURE(32), the kernel's "get a feature report" request for a 32-byte
# buffer: _IOC(_IOC_READ | _IOC_WRITE, 'H', 0x07, 32). The only ioctl used here.
HIDIOCGFEATURE_32 = 0xC0204807

HIDRAW_CLASS = Path("/sys/class/hidraw")


class Refused(Exception):
    """A reason not to go on, for the person running the script."""


def get_features(node: str) -> dict[int, bytes | OSError]:
    """The only hardware access: one feature GET per report id, and no other
    request. Each reply is what the kernel says came back; a failed GET is kept
    as its error."""
    import fcntl

    replies: dict[int, bytes | OSError] = {}
    fd = os.open(node, os.O_RDONLY | os.O_CLOEXEC)
    try:
        for rid in REPORT_IDS:
            buf = bytearray(REPORT_LEN)
            buf[0] = rid
            try:
                n = fcntl.ioctl(fd, HIDIOCGFEATURE_32, buf)
            except OSError as e:
                replies[rid] = e
            else:
                replies[rid] = bytes(buf[:n])
    finally:
        os.close(fd)
    return replies


def read_uevents(root: Path = HIDRAW_CLASS) -> dict[str, str]:
    """hidraw device name -> the text of its device's uevent file (sysfs only)."""
    found = {}
    for entry in sorted(root.iterdir()) if root.is_dir() else []:
        try:
            found[entry.name] = (entry / "device" / "uevent").read_text()
        except OSError:
            continue
    return found


def find_base(uevents: dict[str, str]) -> str:
    """The one hidraw device whose HID_ID is the Base's. Refuses none or several."""
    matches = []
    for name, text in sorted(uevents.items()):
        if not re.fullmatch(r"hidraw[0-9]+", name):
            continue
        for line in text.splitlines():
            m = re.fullmatch(r"HID_ID=([0-9A-Fa-f]+):([0-9A-Fa-f]+):([0-9A-Fa-f]+)", line.strip())
            if m and int(m.group(2), 16) == VENDOR_ID and int(m.group(3), 16) == PRODUCT_ID:
                matches.append(name)
    if not matches:
        raise Refused(
            f"no Base found (no hidraw device with USB id {VENDOR_ID:04x}:{PRODUCT_ID:04x}). "
            "Is it plugged in? Nothing was read."
        )
    if len(matches) > 1:
        raise Refused(f"{len(matches)} Bases found ({', '.join(matches)}); unplug all but one. Nothing was read.")
    return matches[0]


def reply_problem(rid: int, reply: bytes | OSError) -> str | None:
    """Why a reply cannot be used, or None if it can."""
    if isinstance(reply, OSError):
        return f"the GET failed: {reply.strerror or reply} (errno {reply.errno})"
    if not reply:
        return "the reply was empty"
    if reply[0] != rid:
        return f"the reply is for {reply[0]:02x}, not {rid:02x}: {reply.hex()}"
    need = MIN_LEN.get(rid, 1)
    if len(reply) < need:
        return f"the reply is {len(reply)} bytes, too short to decode ({need} needed): {reply.hex()}"
    return None


def ascii_text(b: bytes) -> str:
    return b.decode("ascii", "replace").rstrip("\x00 ")


def firmware_entry(reply: bytes) -> dict[str, str]:
    """`<id> <length> <4 checksum bytes> <11-character version>`."""
    return {
        "crc": f"{int.from_bytes(reply[2:6], 'little'):08x}",
        "version": ascii_text(reply[6:17]),
    }


def serial_of(reply: bytes) -> str:
    """`<id> <length> <ASCII serial>`; a length past the reply is cut to it."""
    n = min(reply[1], len(reply) - 2)
    return ascii_text(reply[2 : 2 + n])


def shape(replies: dict[int, bytes | OSError]) -> dict:
    """The JSON record, from the replies alone."""
    good: dict[int, bytes] = {}
    errors: dict[str, str] = {}
    for rid in sorted(replies):
        problem = reply_problem(rid, replies[rid])
        if problem is None:
            good[rid] = replies[rid]  # type: ignore[assignment]
        else:
            errors[f"{rid:02x}"] = problem
    out: dict = {}
    for rid, name in FIRMWARE.items():
        out[name] = firmware_entry(good[rid]) if rid in good else None
    out["serial"] = serial_of(good[SERIAL]) if SERIAL in good else None
    out["raw"] = {f"{rid:02x}": reply.hex() for rid, reply in sorted(good.items())}
    out["errors"] = errors
    return out


class SelfTestFailed(Exception):
    """A self-test check that did not hold."""


def check(holds: bool, what: object) -> None:
    """A self-test check. Not `assert`, which `python3 -O` would skip."""
    if not holds:
        raise SelfTestFailed(str(what))


def self_test() -> None:
    def reply(rid: int, payload: bytes) -> bytes:
        return (bytes([rid, len(payload)]) + payload).ljust(REPORT_LEN, b"\x00")

    canned: dict[int, bytes | OSError] = {
        0x2D: reply(0x2D, (0x0A0B0C0D).to_bytes(4, "little") + b"09.08.07.06"),
        0x2E: reply(0x2E, bytes([0xCD, 0xAB, 0x34, 0x12]) + b"01.02.03.04"),
        0x2F: reply(0x2E, (0x11111111).to_bytes(4, "little") + b"05.05.05.05"),  # for another id
        0x30: reply(0x30, b"MHTEST0001"),
        0x31: OSError(errno.EPIPE, "Broken pipe"),
        0x32: bytes([0x32, 0x01, 0x50]),  # a short reply is kept as it came
        0x33: b"",
        0x34: reply(0x34, b"\x09"),
        0x35: reply(0x35, b"\x00"),
        0x36: reply(0x36, b""),
    }
    got = shape(canned)
    check(list(got) == ["loader", "application", "backup", "serial", "raw", "errors"], list(got))
    # The checksum bytes on the wire are cd ab 34 12; the crc reads them as a
    # little-endian number, as mh-backup vendor-image prints its CRC32.
    check(got["application"] == {"crc": "1234abcd", "version": "01.02.03.04"}, got["application"])
    check(got["loader"] == {"crc": "0a0b0c0d", "version": "09.08.07.06"}, got["loader"])
    check(got["backup"] is None, got["backup"])
    check(got["serial"] == "MHTEST0001", got["serial"])
    check(set(got["raw"]) == {"2d", "2e", "30", "32", "34", "35", "36"}, got["raw"])
    check(got["raw"]["2e"].startswith("2e0fcdab3412"), got["raw"]["2e"])
    check(len(got["raw"]["2e"]) == 64 and len(got["raw"]["30"]) == 64, got["raw"])
    check(got["raw"]["32"] == "320150", got["raw"]["32"])
    check(set(got["errors"]) == {"2f", "31", "33"}, got["errors"])
    check(got["errors"]["2f"].startswith("the reply is for 2e, not 2f"), got["errors"]["2f"])
    check(got["errors"]["31"] == "the GET failed: Broken pipe (errno 32)", got["errors"]["31"])
    check(got["errors"]["33"] == "the reply was empty", got["errors"]["33"])
    json.dumps(got)

    # A firmware reply too short for its version, and a serial reply with no
    # length byte, are errors and are not decoded.
    short = shape({0x2E: reply(0x2E, b"\x01\x02\x03\x04")[:10], 0x30: b"\x30"})
    check(short["application"] is None and short["serial"] is None, short)
    check(set(short["errors"]) == {"2e", "30"} and short["raw"] == {}, short)
    # Nothing answered at all.
    empty = shape({})
    check(empty["application"] is None and empty["raw"] == {} and empty["errors"] == {}, empty)
    # A serial length past the reply is cut to the reply.
    check(serial_of(bytes([0x30, 200]) + b"AB") == "AB", "serial length clamp")

    # Finding the Base: by vendor and product id only, exactly one.
    base = "HID_ID=0003:00002516:000001F6\nHID_NAME=x\n"
    key = "HID_ID=0003:00002516:000001FE\n"
    other = "HID_ID=0003:0000046D:000001F6\n"
    check(find_base({"hidraw3": base, "hidraw1": key, "hidraw0": other}) == "hidraw3", "find_base, one Base")
    check(find_base({"hidraw7": "DRIVER=x\nHID_ID=0003:00002516:000001f6\n"}) == "hidraw7", "find_base, lower case")
    for refused in ({}, {"hidraw1": key, "hidraw0": other}, {"hidraw0": base, "hidraw2": base}, {"../x": base}):
        try:
            find_base(refused)
        except Refused:
            pass
        else:
            raise SelfTestFailed(f"find_base accepted {refused}")

    check(HIDIOCGFEATURE_32 == (3 << 30) | (REPORT_LEN << 16) | (ord("H") << 8) | 0x07, "the ioctl number")
    check(REPORT_IDS == [0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36], REPORT_IDS)
    print("base-info: self-test ok")


def main() -> int:
    ap = argparse.ArgumentParser(
        description="Read the MasterHub Base's feature reports 2d to 36 and print them as JSON. Reads only."
    )
    ap.add_argument("--self-test", action="store_true", help="check the decoding on canned bytes; opens no device")
    args = ap.parse_args()
    if args.self_test:
        try:
            self_test()
        except SelfTestFailed as e:
            print(f"base-info: self-test FAILED: {e}", file=sys.stderr)
            return 1
        return 0

    try:
        node = "/dev/" + find_base(read_uevents())
    except Refused as e:
        print(f"base-info: {e}", file=sys.stderr)
        return 1
    try:
        replies = get_features(node)
    except PermissionError:
        print(
            f"base-info: no access to {node}. Install 70-masterhub-hidraw.rules "
            "(tools/base-info/README.md), then unplug the Base and plug it back in. Nothing was read.",
            file=sys.stderr,
        )
        return 1
    except OSError as e:
        print(f"base-info: cannot open {node}: {e}. Nothing was read.", file=sys.stderr)
        return 1
    print(json.dumps(shape(replies), indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
