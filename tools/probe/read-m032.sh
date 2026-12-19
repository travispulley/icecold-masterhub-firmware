#!/usr/bin/env bash
# Read the Base's M032 flash twice, read-only, through a debug probe (a Raspberry
# Pi Pico running debugprobe, or a Flipper Zero running the DAP Link app).
#
#   tools/probe/read-m032.sh <outdir>
#
# Leaves <outdir>/read1/ and <outdir>/read2/, each with aprom.bin and
# ldrom.bin (the layout `mh-backup verify-m032` reads), and the OpenOCD output
# of each read in <outdir>/read1.log and <outdir>/read2.log.
#
# The only OpenOCD command file it ever runs is tools/probe/m032-read.cfg, and
# only after `mh-backup check-cfg` passes on it and its last command is
# `shutdown`. It takes no option and passes nothing from the caller to OpenOCD.
#
# Procedure: docs/backup-and-restore/base.md
# Why it cannot write, erase or reset the chip: docs/backup-and-restore/tool-review.md
#
# Exit codes: 0 both reads done; 1 usage or setup problem (nothing was read);
# 2 the command file was refused (nothing was read); 3 no probe, more than one,
# or no access to it (nothing was read); 4 OpenOCD failed during a read.
set -euo pipefail

readonly IMAGE=localhost/masterhub-openocd:0.12.0-3b2
# Two kinds of probe are accepted, and exactly one probe in all.
#
# 1. The Raspberry Pi debugprobe firmware, on a Pico or on the Debug Probe
#    (debugprobe src/usb_descriptors.c: idVendor 0x2E8A, idProduct 0x000c).
readonly PICO_VID=2e8a PICO_PID=000c
# 2. A Flipper Zero running the DAP Link app (github.com/flipperdevices/
#    flipperzero-good-faps, folder dap_link, commit
#    6b838dc6ac03a6675048957063a35a7ed4f41f20, usb/dap_v2_usb.c: DAP_HID_VID
#    0x0483, DAP_HID_PID 0x5740, product string below). That id is also the
#    id a Flipper has without the app, so the id alone never identifies it:
#    the product string must match as well. A device that does not match is
#    not "the probe" and is not counted.
readonly FLIPPER_VID=0483 FLIPPER_PID=5740
readonly FLIPPER_PRODUCT='Combined VCP and CMSIS-DAP Adapter'
# Fixed OpenOCD options, before the command file: no gdb, telnet or Tcl
# server may listen while the probe is attached (tool-review.md lists why).
readonly -a OPENOCD_FIXED=(-c "gdb_port disabled" -c "telnet_port disabled" -c "tcl_port disabled")
# A read that takes longer than this has gone wrong.
readonly TIMEOUT_S=300

here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
repo=$(cd -- "$here/../.." && pwd -P)
readonly here repo
readonly CFG_SRC=$here/m032-read.cfg

say() { printf 'read-m032: %s\n' "$*" >&2; }
fail() {
	local code=$1
	shift
	say "$*"
	exit "$code"
}
usage() { fail 1 "usage: tools/probe/read-m032.sh <outdir>  (no options)"; }

# The last command in a command file: the last line that is not blank and not
# a comment, with spaces, tabs and carriage returns trimmed from both ends.
last_command() {
	local line last=
	while IFS= read -r line || [[ -n $line ]]; do
		line=${line%$'\r'}
		line="${line#"${line%%[![:blank:]]*}"}"
		line="${line%"${line##*[![:blank:]]}"}"
		line=${line%$'\r'}
		[[ -z $line || $line == \#* ]] && continue
		last=$line
	done <"$1"
	printf '%s' "$last"
}

# Refuse a command file unless mh-backup check-cfg passes and it ends with shutdown.
check_cfg() {
	local file=$1
	if ! (cd -- "$repo" && cargo run --quiet --locked -p mh-backup -- check-cfg "$file"); then
		fail 2 "STOP: mh-backup check-cfg refused the command file (or could not run). Nothing was read."
	fi
	if [[ "$(last_command "$file")" != shutdown ]]; then
		fail 2 "STOP: the command file's last command is not 'shutdown'. Nothing was read."
	fi
}

# The one attached debug probe, printed as "<kind> <device node>", where kind
# is pico or flipper. Reads /sys only.
find_probe() {
	local d vid pid product kind found=() kinds=()
	for d in /sys/bus/usb/devices/*; do
		[[ -r $d/idVendor && -r $d/idProduct ]] || continue
		vid=$(<"$d/idVendor")
		pid=$(<"$d/idProduct")
		kind=
		if [[ $vid == "$PICO_VID" && $pid == "$PICO_PID" ]]; then
			kind=pico
		elif [[ $vid == "$FLIPPER_VID" && $pid == "$FLIPPER_PID" ]]; then
			# A device without a readable product attribute does not match.
			product=
			if [[ -r $d/product ]]; then
				product=$(<"$d/product") || product=
			fi
			if [[ $product == "$FLIPPER_PRODUCT" ]]; then
				kind=flipper
			fi
		fi
		if [[ -n $kind ]]; then
			kinds+=("$kind")
			found+=("$(printf '/dev/bus/usb/%03d/%03d' "$((10#$(<"$d/busnum")))" "$((10#$(<"$d/devnum")))")")
		fi
	done
	if ((${#found[@]} == 0)); then
		fail 3 "STOP: no debug probe found (USB id $PICO_VID:$PICO_PID, or $FLIPPER_VID:$FLIPPER_PID with the product \"$FLIPPER_PRODUCT\"). Is the Pico plugged in, running debugprobe, or the Flipper plugged in with the DAP Link app running? Nothing was read."
	fi
	if ((${#found[@]} > 1)); then
		fail 3 "STOP: ${#found[@]} debug probes found (${kinds[*]}); unplug all but one, and leave the DAP Link app on a Flipper with the Back button. Nothing was read."
	fi
	if [[ ! -r ${found[0]} || ! -w ${found[0]} ]]; then
		fail 3 "STOP: no access to the probe (${found[0]}). Install 71-debug-probe.rules and replug the probe (a Flipper: leave the DAP Link app, replug, start it again) (base.md, step 2). Nothing was read."
	fi
	printf '%s %s' "${kinds[0]}" "${found[0]}"
}

check_image() {
	local want have
	want=$(sha256sum "$here/Containerfile" | cut -d' ' -f1)
	have=$(podman image inspect --format '{{index .Labels "masterhub.containerfile-sha256"}}' "$IMAGE" 2>/dev/null || true)
	if [[ $have != "$want" ]]; then
		say "The OpenOCD image is missing or was built from another Containerfile. Build it once (needs the network):"
		say "  podman build --label masterhub.containerfile-sha256=$want -t $IMAGE $here"
		fail 1 "Nothing was read."
	fi
}

# One read into $out/read$1, logged to $out/read$1.log.
read_once() {
	local n=$1 dir=$out/read$1 status
	mkdir -- "$dir"
	say "read $n of 2: the Base's Lighting stops while the probe holds the chip."
	set +e
	podman run --rm --pull never --network none --read-only \
		--cap-drop all --security-opt no-new-privileges --security-opt label=disable \
		--device "$node" \
		--volume "$cfg:/cfg/m032-read.cfg:ro" \
		--volume "$dir:/out:rw" \
		--workdir /empty --timeout "$TIMEOUT_S" \
		"$IMAGE" "${OPENOCD_FIXED[@]}" -f /cfg/m032-read.cfg 2>&1 | tee -- "$out/read$n.log"
	status=${PIPESTATUS[0]}
	set -e
	if ((status != 0)); then
		say "What read $n left in $dir:"
		ls -l -- "$dir" >&2
		fail 4 "STOP: OpenOCD failed in read $n (exit $status). Do not run this again. If the Base's Lighting stays frozen, follow the STOP routine in docs/backup-and-restore/base.md: with a Flipper, switch the Flipper off before the Base is unplugged."
	fi
	if [[ ! -s $dir/aprom.bin || ! -s $dir/ldrom.bin ]]; then
		fail 4 "STOP: read $n ended without aprom.bin and ldrom.bin."
	fi
}

(($# == 1)) || usage
[[ $1 != -* ]] || usage
[[ $1 != *[,:]* && $1 != *[[:cntrl:]]* ]] || fail 1 "the output folder's path may not contain ':', ',' or control characters"

mkdir -p -- "$1"
out=$(cd -- "$1" && pwd -P)
readonly out
[[ $out != *[,:]* && $out != *[[:cntrl:]]* ]] || fail 1 "the output folder's path may not contain ':', ',' or control characters"
for f in read1 read2 read1.log read2.log; do
	if [[ -e $out/$f || -L $out/$f ]]; then
		fail 1 "$out already holds $f; give a folder without earlier reads. Nothing was read."
	fi
done

# Check a private copy, then hand OpenOCD that same copy: the file checked is
# the file run, whatever happens to the original meanwhile.
work=$(mktemp -d "${XDG_RUNTIME_DIR:-${TMPDIR:-/tmp}}/read-m032.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
cfg=$work/m032-read.cfg
cp -- "$CFG_SRC" "$cfg"
chmod 0444 -- "$cfg"
readonly cfg

check_cfg "$cfg"
check_image
probe=$(find_probe)
read -r kind node <<<"$probe"
readonly kind node
case $kind in
pico) kind_text="Raspberry Pi Pico (debugprobe)" ;;
flipper) kind_text="Flipper Zero (DAP Link app)" ;;
*) fail 3 "STOP: internal error: unknown probe kind. Nothing was read." ;;
esac
say "probe: $kind_text at $node; command file checked; image $IMAGE"

read_once 1
sleep 2
read_once 2

say "both reads done:"
ls -l -- "$out/read1" "$out/read2" >&2
say "next: mh-backup verify-m032 (base.md, step 8)."
