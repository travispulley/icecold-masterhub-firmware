# Review: OpenOCD for the Base's read-only backup

Before anything of ours runs on the Base, its flash is read out with a debug
probe and OpenOCD ([base.md](base.md)). The rule is "preserve, don't destroy":
nothing on that path may erase or write the chip's flash or its configuration
words. This note checks that rule against the source of the exact OpenOCD that
runs, and records how the wrapper keeps everything else out.

The procedure is not usable unless the gate at the end of the five questions
passes. It does (see "The gate").

## What runs

| | |
| --- | --- |
| Image recipe | `tools/probe/Containerfile` |
| Base image | `docker.io/library/debian:trixie@sha256:2dc419c6d7fe3dad0a2f9fd469c34cc90b0f9ba642d8fde837fe3d7d34a0e7f1` (Debian 13.7, created 2026-10-27) |
| OpenOCD | Debian package `openocd` `0.12.0-3+b2` (`openocd_0.12.0-3+b2_amd64.deb`, SHA-256 `28c1d7bda2fa002d2018a720332d74e225da24f0f03f61c0e2a662ef38098869`); `openocd --version` prints `Open On-Chip Debugger 0.12.0` |
| Image as built on 2026-12-09 | ID `d3049b04a8a175d329ac4e388317e8a882069760e6f570b417779c678231c2f4`; `/usr/bin/openocd` SHA-256 `c53d287c16aa80be671145361c561dcbc8b5586cfdb2d7e4825b617981954309` |
| Command file | `tools/probe/m032-read.cfg`, the only one ever run |
| Wrapper | `tools/probe/read-m032.sh` |

A rebuild gets a new image ID (layers carry timestamps). The two pins, the base
image digest and the package version, are what make it the same tool.

### The source that was read

- OpenOCD's git, tag `v0.12.0` (tag object `5cc204e035530d806f308be5ac22552fdb298a02`,
  commit `9ea7f3d647c8ecf6b0f1424002dfc3f4504a162c`), from
  `https://git.code.sf.net/p/openocd/code`. File and function names below are
  at that tag.
- Debian's source for the package: `openocd_0.12.0.orig.tar.bz2` (SHA-256
  `af254788be98861f2bd9103fe6e60a774ec96a8c374744eef9197f6043075afa`, as in
  `openocd_0.12.0-3.dsc`) and `openocd_0.12.0-3.debian.tar.xz` (SHA-256
  `cdc7c137760159ba46ecc5e1ce729a32430779f019ed2a2b133b06642a2832d3`).
- Every file cited below is byte-identical between the orig tarball and the
  git tag (compared file by file).
- Debian's five patches touch the build files, the jimtcl glue, and two
  files cited here: `src/openocd.c` and `src/helper/command.c`
  (`jimtcl-expr-0.81-onwards.patch`). That patch removes a deprecation wrapper
  around the Tcl `expr` command and makes command dispatch call
  `target_call_timer_callbacks()` (the target poll, below) before each
  command. It changes no flash, target or adapter code.
- The scripts in the image, `/usr/share/openocd/scripts/target/numicro.cfg`
  and `target/swj-dp.tcl`, have the same SHA-256 as the tag's
  (`22c6127c…ddc9ebe` and `aad13200…b10410a`).

### The plan asked for a driver that names the M032. None is packaged.

The plan called for a packaged OpenOCD whose NuMicro flash driver names the
M032 family. No packaged OpenOCD does:

- `v0.12.0` (January 2023) is OpenOCD's latest release tag (checked
  2026-12-09). Its `src/flash/nor/numicro.c` lists older NuMicro families
  only (NUC1xx, M05x, Mini5x, Nano1xx, NUC4xx and the like), with register
  addresses in the 0x5000_xxxx block.
- M031/M032 entries exist only on OpenOCD's development branch (seen at
  commit `48c0ce984b68fda63fbafa01db39818a242d48fb`, 2026-12-09), in no release.
- Every Debian suite ships 0.12.0: bookworm `0.12.0-1`, trixie `0.12.0-3+b2`,
  forky and sid `0.12.0-4`.

For a read this costs nothing: the read path never reaches the flash driver
(question 2), and if it did, the driver could not recognise this chip and its
register addresses are not this chip's (question 3). Writing to the chip, in a
later stage, needs a different build and a review of its own.

## The five questions

### 1. What do `init` and `halt` write to the chip?

Debug registers only: registers of the debug port and access port, and the
core's debug registers in the System Control Space and debug blocks at
0xE000_xxxx. Nothing in SRAM, in the peripherals or in flash.

`init` (`src/openocd.c`, `handle_init_command`) runs, in order:

- `target init` (`src/target/target.c`, `handle_target_init_command`): sets up
  OpenOCD's own structures and runs `init_target_events`
  (`src/target/startup.tcl`), which attaches `reset init`, `reset halt` and
  `halt` to the events `gdb-flash-erase-start`, `gdb-flash-write-end` and
  `gdb-attach`. Only the gdb server raises those events, and it is disabled
  (below). No target access.
- Adapter init (`src/jtag/drivers/cmsis_dap.c`, `cmsis_dap_init`): opens the
  probe, `DAP_Connect`, clock and transfer settings, LEDs. It would hold the
  reset line during connect only if `reset_config` said `connect_assert_srst`;
  `numicro.cfg` sets `reset_config none`.
- `dap init` (`src/target/adi_v5_swd.c`, `swd_connect` and
  `swd_connect_single`; `src/target/arm_adi_v5.c`, `dap_dp_init`): the
  JTAG-to-SWD line sequence, a read of DPIDR, a write to the debug port's
  ABORT register to clear sticky errors, and writes to its CTRL/STAT register
  to request debug and system power-up and turn on overrun detection.
- `target_examine` (`src/target/cortex_m.c`, `cortex_m_examine`):
  `mem_ap_init` writes the access port's CSW and TAR (transfer size and
  address, not memory). Then, through the access port: reads CPUID; writes
  DHCSR (0xE000_EDF0) with C_DEBUGEN if it is not set; writes DEMCR
  (0xE000_EDFC) with TRCENA (the vector-catch bits stay 0: nothing sets
  `cortex_m vector_catch`); writes 0 to every breakpoint comparator FP_COMPn
  (from 0xE000_2008); `cortex_m_dwt_setup` writes 0 to every watchpoint
  comparator's FUNCTION register (from 0xE000_1028).
- `flash init` (`src/flash/nor/tcl.c`, `handle_flash_init_command` and
  `flash_init_drivers`): registers the `flash` commands. No target access.
- `nand init`, `pld init`, `tpiu init`: nothing is configured for them.
- `gdb_target_add_all` (`src/server/gdb_server.c`, `gdb_target_add_one`): with
  `gdb_port disabled` it opens nothing.
- `_run_post_init_commands` (`src/helper/startup.tcl`): runs only what a
  script added to `post_init_commands`; neither `numicro.cfg` nor
  `swj-dp.tcl` adds anything.

Before `init`, `numicro.cfg` also runs `cortex_m reset_config sysresetreq`
(inside `if {![using_hla]}`, so it runs with CMSIS-DAP). It touches no target:
it only stores a choice of reset method (`src/target/cortex_m.c`,
`handle_cortex_m_reset_config_command`). The method chosen, if a reset were
ever asserted, is a write of SYSRESETREQ to AIRCR. That method is acted on
only when a reset is asserted (`cortex_m_assert_reset`), and nothing on the
read path asserts one: no reset command passes `check-cfg`, `init` and `halt`
do not reset, and the reset procs below never run with CMSIS-DAP. On the read
path the line is inert.

`halt` (`src/target/target.c`, `handle_halt_command` → `target_halt` →
`cortex_m_halt`) writes DHCSR with C_HALT, then waits. On the halt,
`cortex_m_poll` runs `cortex_m_debug_entry`: DHCSR again (C_HALT kept, C_STEP
and C_MASKINTS cleared), a write-one-to-clear of DFSR (0xE000_ED30, `cortex_m_clear_halt`), and the core
registers read through DCRSR and DCRDR (0xE000_EDF4 and 0xE000_EDF8,
`cortex_m_fast_read_all_regs`, which writes DCRDR back as it found it).

Two paths that run without being asked, and what they can do:

- The target poll (`src/target/target.c`, `handle_target`, a 100 ms timer,
  and before each command under Debian's patch) calls `cortex_m_poll`. If the
  chip reports a reset of its own (S_RESET_ST), `cortex_m_endreset_event`
  rewrites DCRDR, DHCSR, DEMCR, enables the breakpoint unit (FP_CTRL,
  0xE000_2000, `cortex_m_enable_fpb`) and restores the comparators (all 0).
  Debug registers again.
- `handle_target` would run the Tcl procs `srst_deasserted` and
  `power_restore`, which call `reset init` (`src/jtag/startup.tcl`), but only
  when `sense_handler` sees the adapter report SRST or power changes.
  `jtag_power_dropout` and `jtag_srst_asserted` (`src/jtag/core.c`) report
  "no change" unless the adapter driver implements those hooks, and no adapter
  driver in 0.12.0 does, CMSIS-DAP included.

Expected answer, "debug registers only": confirmed.

### 2. Does the read path reach the flash driver?

No, for any of `init`, `halt`, `dump_image`, `mdw`, `resume` (and
`shutdown`). And OpenOCD does not probe flash banks by itself at `init`.

- `dump_image` (`src/target/target.c`, `handle_dump_image_command`) opens the
  output file, then reads in 4 KB pieces with `target_read_buffer` →
  `cortex_m_read_memory` → `mem_ap_read_buf`, which writes only the access
  port's CSW and TAR and reads DRW. It opens the file before reading, so a
  read that fails leaves an empty or short file behind.
- `mdw` (`handle_md_command`): `target_read_memory` or
  `target_read_phys_memory`, the same reads. (`m032-read.cfg` has no `mdw`.)
- `resume` (`handle_resume_command` → `target_resume` → `cortex_m_resume`):
  frees work areas (none was allocated, and `numicro.cfg` sets
  `-work-area-backup 0`, so nothing is written back), arms breakpoints and
  watchpoints (none set), `armv7m_maybe_skip_bkpt_inst` (acts only after a
  breakpoint halt, and only reads), `armv7m_restore_context` (writes back core
  registers marked dirty; nothing in this path marks one), then DHCSR with
  C_HALT cleared.
- `shutdown` (`src/server/server.c`, `handle_shutdown_command`) ends the
  command file. On the way out (`src/openocd.c`, `openocd_main`):
  `server_quit` → `target_quit` → `target_destroy` → `cortex_m_deinit_target`
  frees memory; `flash_free_all_banks` frees memory; `dap_cleanup_all` →
  `swd_quit` sends the SWD-to-JTAG line sequence; `adapter_quit` →
  `cmsis_dap_quit` sends `DAP_Disconnect` and turns the LEDs off. None of these
  touches a target register.

Where the flash driver's probe, erase and write can be called from: the
`flash` commands (`src/flash/nor/tcl.c`), the driver's own `numicro` commands,
the Tcl proc `program` (`src/flash/startup.tcl`), and the gdb server's memory
map, `vFlashErase` and `vFlashWrite` (`src/server/gdb_server.c`). A search of
`src/` outside `src/flash/` finds no other caller of
`get_flash_bank_by_num`, `get_flash_bank_by_addr`, `flash_erase_address_range`
or `flash_write`. At configuration time, `flash bank` runs
`numicro_flash_bank_command`, which only allocates the bank's private data.
`numicro.cfg` declares four banks (0x0000_0000, 0x0001_F000, 0x0010_0000,
0x0030_0000), all with size 0, "probed later"; nothing in the read path
probes them.

### 3. If the probe function did run, what would it write?

At v0.12.0, nothing. `numicro_probe` calls `numicro_get_cpu_type`, which reads
one word at 0x5000_0000 (the part ID register on the older NuMicro parts) and
looks it up in its table, then `numicro_get_flash_size`. No write. On the
M032LE3AE, 0x5000_0000 is not the system manager (its registers start at
0x4000_0000; [m032.md](../hardware/m032.md)) and the table has no M031/M032
entry, so the probe would end with "Failed to detect a known part".

The register writes the plan expected are in `numicro_init_isp`, which the
probe does not call. It runs `numicro_reg_unlock` (0x59, 0x16, 0x88 to the
register-protection register at 0x5000_0100, if it reads as locked), sets the
ISP, SRAM and tick clock enables at 0x5000_0204, sets ISPEN, CFGUEN, APUEN,
LDUEN and ISPFF in ISPCON at 0x5000_C000, and writes 1 to an undocumented
register at 0x5000_C01C. These are register writes, not flash writes, but they
enable flash updates on the parts the driver knows. They are reached only from
`numicro_protect_check` (`flash info`, `flash protect_check`),
`numicro_erase`, `numicro_write` and the `numicro read_isp`, `write_isp` and
`chip_erase` commands. On the M032 every one of those addresses is outside its
system manager and flash controller (0x4000_0100 and 0x4000_C000 per the TRM),
so they would not reach them; none is in the read path anyway.

### 4. Which commands erase or write flash or the configuration words?

In this driver:

- `numicro_erase`: ISP page erase (command 0x22) for each sector, through
  ISPCMD, ISPADR and ISPTRG.
- `numicro_write`: ISP program (0x21), through a small algorithm in SRAM or
  word by word.
- `numicro write_isp <address> <value>`: one ISP program, at any address, the
  configuration words included.
- `numicro chip_erase`: the undocumented whole-chip erase (0x26).
- `numicro read_isp <address>` writes no flash, but enables flash updates
  through `numicro_init_isp` first.

Through OpenOCD's generic commands, which call the driver:
`flash erase_sector`, `flash erase_address`, `flash write_bank`,
`flash write_image`, `flash fillw`/`fillh`/`fillb`/`filld`, `flash protect`,
and the `program` proc. Others that run code in the chip's SRAM:
`flash erase_check`, `verify_image`. Without the driver, plain memory writes
can drive the flash controller by hand (`mww`, `mwh`, `mwb`, `mwd`,
`write_memory`, `array2mem`, `load_image`). And every form of reset.

`mh-backup check-cfg` (`tools/mh-backup/src/cfg.rs`) was run on a one-line
file of each of these, and of the usual ways to smuggle one in. Every one was
refused with exit 2:

| Line | Refused because |
| --- | --- |
| `flash erase_sector 0 0 last`, `flash erase_address 0x0 0x20000`, `flash write_bank 0 x.bin`, `flash write_image erase x.bin`, `flash fillw 0x0 0xffffffff 1`, `flash protect 0 0 last off`, `flash erase_check 0`, `flash probe 0`, `flash info 0`, `flash mdw 0x300000 3`, `flash read_bank 0 x.bin` | command not on the allow list |
| `numicro write_isp 0x300000 0xffffffff`, `numicro chip_erase`, `numicro read_isp 0x300000` | command not on the allow list |
| `load_image x.bin 0x0`, `mww`/`mwh`/`mwb`/`mwd 0x4000c000 0x1`, `write_memory 0x4000c000 32 1`, `array2mem a 32 0x4000c000 1`, `verify_image x.bin`, `reg pc 0x0`, `step`, `bp 0x0 2 hw` | command not on the allow list |
| `program x.bin verify reset exit`, `reset`, `reset halt`, `reset init`, `soft_reset_halt`, `init_reset startup`, `adapter assert srst`, `adapter srst delay 100`, `cortex_m reset_config sysresetreq` | nothing that resets is allowed |
| `adapter assert trst`, `adapter deassert trst`, `adapter list`, `adapter` | `adapter` is allowed only as `driver`, `speed`, `serial` or `usb`, with a value |
| `NuMicro.cpu mww 0x4000c000 1`, `eval mww 0x0 0x0`, `source evil.cfg`, `gdb_port 3333` | command not on the allow list |
| `dump_image x.bin 0x0 0x4; mww 0x0 0x0`, `init; mww 0 0` | `;` is not allowed |
| `dump_image [mww 0x0 0x0] 0x0 0x4`, `source [find target/other.cfg]` | `[` and `]` are not allowed |
| `dump_image $x 0x0 0x4`, `echo {mww 0 0}` | character not on the allow list |

What the allow list does let through, and why none of it writes the chip:
`echo` prints; `adapter` passes only as `adapter driver`, `adapter speed`,
`adapter serial` or `adapter usb`, each with a value, which choose the probe
and set its clock (every other `adapter` form is refused, `assert` and
`deassert` included); `transport` selects or initialises the transport;
`dump_image` and `mdw` read. The reset line is not wired anyway
([base.md](base.md), step 5), so no command can pull the chip's nRESET.

### 5. Does a plain memory read reach the loader and the configuration words?

From [m032.md](../hardware/m032.md), "Reading each region": the manual does
not say what a debug probe sees through a plain read, for any region. For the
CPU it says:

- **LDROM** (loader, 4 KB at 0x0010_0000) is in the system memory map in both
  boot modes with IAP; booted from APROM without IAP, "CPU program cannot run
  to access LDROM". Which mode the Base uses is set by CONFIG0, which has not
  been read.
- **CONFIG0 to CONFIG2** are not in either system memory map. The manual
  places them only in the flash memory map, for the flash controller's ISP
  commands. A plain read at 0x0030_0000 is not described.
- **APROM's first 512 bytes** follow the vector remap (VECMAP) in the IAP
  modes. If it does not point at APROM's first page, a plain read of address
  0 returns another page, and `aprom.bin` would not match the vendor image at
  its start (`verify-m032` exit 6).

So:

- `m032-read.cfg` tries one plain read of LDROM, after the APROM read. A
  plain read is harmless. If it errors, or `verify-m032` finds the loader
  missing, short, blank, implausible (exit 8) or an exact copy of the
  application's first 4096 bytes (exit 10, what a read of an unmapped region
  that aliases address 0 would return), that is a stop and a decision for the
  owner (base.md, "Needs a decision").
- The configuration words are not read, and no `config.txt` is written. The
  only documented way to read them is the flash controller's ISP read, which
  needs register writes (unlocking `SYS_REGLCTL`, setting ISPEN; m032.md)
  first. That is a workaround through the flash controller and is not built
  here. base.md marks them "needs a decision".

## The gate

Question 1 found only debug-register writes; question 2 found no path from
`init`, `halt`, `dump_image`, `mdw`, `resume` or `shutdown` to the flash
driver, to the flash controller or to a reset; question 3 found the probe
function writes nothing. Nothing in the read path can erase or write flash or
the configuration words. **The gate passes**, and the procedure is written.

## The wrapper

`tools/probe/read-m032.sh <outdir>` takes one argument, the output folder, and
no options.

1. It refuses an output folder that already holds `read1`, `read2`,
   `read1.log` or `read2.log`, and a path with `:`, `,` or control characters
   (they would break the mount options).
2. It copies `m032-read.cfg` into a private folder (`$XDG_RUNTIME_DIR`), runs
   `mh-backup check-cfg` on the copy (built from the repo with
   `cargo run --locked`), and checks that the copy's last command is
   `shutdown`. It then hands OpenOCD that same copy, so the file checked is the
   file run.
3. It refuses an image not built from the current Containerfile (the image
   carries the Containerfile's SHA-256 as a label).
4. It finds the probe in sysfs, and refuses none or more than one, of either
   kind together, and refuses a device node the user cannot read and write.
   A Pico running debugprobe is found by USB id `2e8a:000c`. A Flipper
   running the DAP Link app is found by USB id `0483:5740` and the USB
   product string `Combined VCP and CMSIS-DAP Adapter`, read from the device's
   `product` attribute: that id alone is also what a Flipper has without the
   app, so a Flipper that does not match is neither the probe nor counted.
   Only that one device node goes into the container.
5. It runs the container twice, into `read1/` and `read2/`, and stops at the
   first failure.

The container run:

```
podman run --rm --pull never --network none --read-only \
  --cap-drop all --security-opt no-new-privileges --security-opt label=disable \
  --device /dev/bus/usb/<bus>/<device> \
  --volume <private copy>:/cfg/m032-read.cfg:ro \
  --volume <outdir>/readN:/out:rw \
  --workdir /empty --timeout 300 \
  localhost/masterhub-openocd:0.12.0-3b2 \
  -c "gdb_port disabled" -c "telnet_port disabled" -c "tcl_port disabled" \
  -f /cfg/m032-read.cfg
```

The fixed `-c` options, and why they are safe:

- `gdb_port disabled`, `telnet_port disabled`, `tcl_port disabled` set
  configuration variables (`COMMAND_CONFIG` commands in
  `src/server/gdb_server.c`, `telnet_server.c`, `tcl_server.c`). They touch
  no target. With them, nothing can connect to OpenOCD while the probe is
  attached: `init` opens the gdb port otherwise (`gdb_target_add_all` in
  `handle_init_command`), and gdb is the one route to the driver's erase and
  write that is not a command in the file. The telnet and Tcl servers would
  start only after the command file, which ends in `shutdown` first, but are
  disabled as well.
- They come before `-f`: OpenOCD runs `-c` and `-f` in the order given
  (`src/helper/options.c`, `parse_cmdline_args`; `parse_config_file`), and
  `init` inside the file must already see them. They are not on the allow
  list, so the command file cannot change them back.
- Nothing from the caller reaches OpenOCD: the script builds this command line
  itself, from constants and the paths it found.

The other options:

- `--device` passes the probe's node and nothing else. OpenOCD's CMSIS-DAP
  search tries to open every USB device it can see in sysfs; in the container
  only the probe's node exists, so it cannot open any other device, the
  MasterHub's included. (Seen in the test without a probe: it tried each
  device on the bus and got "No such device" for each.)
- `--security-opt label=disable`: with SELinux enforcing, a container may not
  open a USB device node passed in with `--device` (tested: "Permission
  denied"). The alternative, the `container_use_devices` boolean, would open
  devices to every container on the machine. The container stays rootless
  (its root is the user), without network, capabilities or a writable root
  filesystem.
- `--network none`: no network at all inside.
- `--read-only`: the image's files cannot be changed during the run. Podman
  still mounts writable in-memory filesystems (tmpfs) on `/tmp`, `/run`,
  `/var/tmp`, `/dev` and `/dev/shm` of a read-only container (seen in
  `/proc/mounts` of this image run this way); they vanish with the container.
  `/out` is the only writable mount that reaches the host's disk, and it is the
  one read folder.
- `--workdir /empty`: OpenOCD's `find` tries the working directory first
  (`src/helper/configuration.c`, `find_file`). `/empty` is empty and
  read-only, so `find target/numicro.cfg` falls through the search list
  (`src/helper/options.c`, `add_default_dirs` and `add_user_dirs`):
  `$HOME/.config/openocd` and `$HOME/.openocd` (absent in the image),
  `/usr/share/openocd/site` (absent), then `/usr/share/openocd/scripts`. The
  container's environment has no `OPENOCD_SCRIPTS` or `XDG_CONFIG_HOME`. The
  test run's log shows `found /usr/bin/../share/openocd/scripts/target/numicro.cfg`
  and `.../target/swj-dp.tcl`.
- `dump_image` writes only under `/out`, which is the one read folder.
- `--timeout 300`: a read that has not finished in five minutes is stopped.
- `--pull never`: the run fetches nothing.

What the wrapper cannot control: the user's own podman configuration. A
`containers.conf` (system-wide or the user's) can add mounts, devices,
environment variables or capabilities to every container, and
`CONTAINER_HOST` or a default podman connection can send the run to another
machine. The review assumes neither has been changed from podman's defaults
on the computer the backup is taken from.

## The probe itself

The five questions above are about what OpenOCD sends. They assume the probe
does only that: it executes the SWD transfers OpenOCD asks for (line
sequences, reads and writes of debug-port and access-port registers) and
returns the answers. A probe is a small computer of its own, so this section
records what the Flipper's app can do beyond that.

Two probes are accepted ([base.md](base.md)): a Pico running Raspberry Pi's
debugprobe, and a Flipper Zero running the DAP Link app. This note does not
review the debugprobe firmware. For the Flipper, the source of the app was
read: <https://github.com/flipperdevices/flipperzero-good-faps>, folder
`dap_link`, commit `6b838dc6ac03a6675048957063a35a7ed4f41f20` (2026-11-27),
app version 1.4. Files read: `application.fam`, `dap_link.c`, `dap_link.h`,
`dap_config.h`, `usb/dap_v2_usb.c`, `gui/scenes/dap_scene_config.c`,
`gui/scenes/dap_scene_help.c`, `gui/scenes/dap_scene_main.c`,
`gui/views/dap_main_view.c`, and in `lib/free-dap/dap.c` `dap_init`,
`dap_disconnect`, the dispatch of vendor commands and the target-reset
command.

What the app does beyond executing transfers:

- **A vendor command restarts the Flipper itself.** CMSIS-DAP vendor command 1
  (command byte `0x81`; OpenOCD sends it for `cmsis-dap cmd 81`) makes the app
  call the Flipper's own power reset (`dap_link.c`, `dap_app_vendor_cmd`). It
  restarts the Flipper, not the chip. The command file cannot issue it:
  `mh-backup check-cfg` allows only the first words `init`, `halt`, `resume`,
  `shutdown`, `adapter` (as `driver`, `speed`, `serial` or `usb`),
  `transport`, `dump_image`, `mdw` and `echo`, plus the one `source` line
  (`tools/mh-backup/src/cfg.rs`). `cmsis-dap` is none of them. Checked on
  2026-12-09: a file holding `cmsis-dap cmd 81`, alone or after
  `adapter driver cmsis-dap`, is refused with exit 2, `command not on the
  allow list`. The fixed `-c` options of the wrapper do not contain it.
- **Its reset output is header pin 4 (PA4), and it is driven.** When OpenOCD
  connects over SWD the app turns pin 4 into a push-pull output and sets it
  high (`dap_config.h`, `DAP_CONFIG_CONNECT_SWD`). OpenOCD lowers it only if
  something asks for a reset, and nothing on the read path can (question 1;
  `reset_config none` in `numicro.cfg`; every reset form is refused by
  `check-cfg`). Pin 4 is not wired ([base.md](base.md), step 5), so neither
  its level nor the CMSIS-DAP "reset target" command (which the app only
  logs) can reach the chip's nRESET. The other JTAG pins, 5 (PB3), 6 (PB2) and
  7 (PC3), are high-impedance while SWD is in use: inputs (pin 7 from the
  app's setup, `dap_init`; pins 5 and 6 also when SWD connects, `dap_config.h`)
  or, after the pin setting is changed or the app is left, analog
  (`dap_link.c`, `dap_deinit_gpio`). OpenOCD runs `transport select swd`, and
  they are not wired either.
- **A USB serial port is bridged to a UART on header pins.** By default header
  pins 15 (labelled `C1`, transmit) and 16 (`C0`, receive) (LPUART1), or 13
  (`TX`) and 14 (`RX`) (USART1), chosen in the app (`dap_link.c`,
  `dap_link.h`, `gui/scenes/dap_scene_config.c`). OpenOCD does not use it.
  Those pins are not wired, so the bridge reaches nothing on the Base.
- **The app's own threads start SWD activity only on a host packet.** Its
  loop waits for the USB events and then calls `dap_process_request` on the
  received packet (`dap_link.c`, `dap_process`, `dap_app_process_v1`,
  `dap_app_process_v2`). Before the loop, `dap_init` makes the pins inputs
  and sets the clock, and moves no SWD data. The UART thread
  (`dap_cdc_process`) handles the serial port only. What the command handlers
  do with a packet was not read line by line (below).
- **The pins it drives when SWD is on are the two it is told to**: header
  pins 2 and 3 (PA7 and PA6) by default, or 10 and 12 (PA14 and PA13) after
  the setting in the app is changed (base.md uses 10 and 12, with 11 as
  ground). The app starts at 2 and 3 every time, and forgets the setting.
  When the app is left, it puts pins 4 to 7 into their analog
  (high-impedance) state, and the pair that was in use too, except that
  pins 10 and 12 are handed back to the Flipper's own debug port
  (`dap_link.c`, `dap_deinit_gpio`). Unplugging the Flipper's USB cable
  changes no pin: the app only notes the disconnect (`dap_link.c`,
  `dap_app_usb_state_callback` and its loop in `dap_process`), so the pins it
  drives stay driven until the app is left or the host sends `DAP_Disconnect`,
  which makes them inputs (`lib/free-dap/dap.c`, `dap_disconnect`;
  `dap_config.h`, `DAP_CONFIG_DISCONNECT`).
- **Pins 10 and 12 before OpenOCD connects.** Neither the app's start nor the
  pin change touches them: `dap_init_gpio` only records which pins to use, and
  `dap_init` sets up the pair chosen at that moment, `2,3` (`dap_link.c`;
  `lib/free-dap/dap.c`, `dap_init`). They are driven push-pull only when
  OpenOCD connects (`dap_config.h`, `DAP_CONFIG_CONNECT_SWD`). Until then they
  are in the state the Flipper's firmware gave them. In the official firmware
  (flipperzero-firmware commit `b5c0f5945306c3852e3d9003c35bbc7d2a6b9242`,
  2026-12-04): at start-up, `furi_hal_rtc.c` (lines 196 to 200) calls
  `furi_hal_debug_enable` if its debug flag is set and
  `furi_hal_debug_disable` if not. Disabled leaves PA13 and PA14, which are
  header pins 12 and 10, analog; enabled makes them the debug port, SWDIO with
  a pull-up and SWCLK with a pull-down (`furi_hal_debug.c`, lines 11 to 26 and
  28 to 37; `targets/f7/furi_hal/furi_hal_resources.c` for the pins). The same
  debug-port state is what the app leaves on pins 10 and 12 when it is left.
  Both states are weak or off, and neither drives the Base.

What was read, and what was not:

- Read: the app source above, at that commit, and the three firmware files
  just named.
- Not read, and so not reviewed: Free-DAP's handling of the commands OpenOCD
  does send (it executes them; their code was not gone through line by line);
  the rest of the Flipper's firmware; qFlipper and Flipper Lab.
- Checked: Flipper's public catalog (the answer of
  <https://catalog.flipperzero.one/api/v0/application/dap_link>, 2026-12-09)
  lists DAP Link at version 1.4, category GPIO, with the source
  `flipperzero-good-faps`, folder `dap_link`. The commit it builds from is in
  the catalog's own repository, `flipperdevices/flipper-application-catalog`,
  `applications/GPIO/dap_link/manifest.yml` (`commit_sha`, read 2026-12-09, last
  changed in commit `141f975781`): `55328b486971e49078a955a7c086e4463fa6843b`.
  That is not the commit read, but the `dap_link` folder has the same git
  tree at both commits (`a22c415fcfde55d809ce6d1af8f5386e5bdb275d`): the
  source is the same.
- Not checked: that the build the app catalog serves is the build of that
  source. The catalog data carries a build hash (`fap_hash`), but its meaning
  is not documented in the pages read here, and the install steps do not
  show it, so no comparison was made. What stands in for it: the wrapper
  accepts only a device that identifies itself as above, the dry run
  (base.md, 2f) shows OpenOCD talks to it, and the two reads and
  `mh-backup verify-m032` compare what came back with the vendor's own image.
  None of that proves that a probe never writes over the SWD wires on its
  own. The source was not searched line by line for that, and the catalog's
  build was not compared with it. What limits the reach is the wiring: only
  SWCLK, SWDIO and GND go to the Base.

## What a read leaves on the chip

- DHCSR's C_DEBUGEN and DEMCR's TRCENA stay set until the next power-on reset.
  The application runs normally; a breakpoint instruction would halt the core
  instead of faulting. Unplugging and replugging the Base clears them, and
  base.md does that after the read.
- If OpenOCD stops between `halt` and `resume` (a failed `dump_image`, the
  timeout, Ctrl-C), the core stays halted: the Base's Lighting stays frozen and
  it stops answering USB. Unplugging and replugging the Base restarts it.
- Nothing else: no flash, SRAM or peripheral register is written.
