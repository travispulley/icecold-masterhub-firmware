use mh_backup::check_cfg;

const GOOD: &str =
    "adapter driver cmsis-dap\nadapter speed 500\nsource [find target/numicro.cfg]\ninit\nhalt\n\
dump_image /out/aprom.bin 0x00000000 0x20000\n# a comment\nresume\nshutdown\n";

#[test]
fn the_read_only_file_passes() {
    assert!(check_cfg(GOOD).is_ok());
}

#[test]
fn writes_and_erases_are_refused() {
    for bad in [
        "flash write_image erase x.bin 0",
        "flash erase_sector 0 0 last",
        "numicro chip_erase",
        "mww 0x4000c00c 0x26",
        "load_image x.bin 0",
        "reg pc 0",
        "source evil.cfg",
        "source [find target/other.cfg]",
        "flash probe 0",
        "halt; flash erase_sector 0 0 0",
        "echo [flash erase_sector 0 0 0]",
        "program x.bin",
        "reset run",
    ] {
        assert!(check_cfg(&format!("{GOOD}{bad}\n")).is_err(), "{bad}");
    }
}

#[test]
fn every_allowed_form_passes_alone() {
    for ok in [
        "adapter driver cmsis-dap",
        "adapter speed 500",
        "transport select swd",
        "source [find target/numicro.cfg]",
        "init",
        "halt",
        "dump_image /out/ldrom.bin 0x00100000 0x1000",
        "mdw 0x5000c000 4",
        "echo hello",
        "echo",
        "resume",
        "shutdown",
        "# only a comment",
        "",
        "   ",
        "  halt  ",
        "\thalt\t",
        "\tadapter\tspeed\t500",
    ] {
        assert!(check_cfg(ok).is_ok(), "{ok:?}");
    }
}

#[test]
fn an_empty_file_or_one_without_init_is_not_an_error() {
    assert!(check_cfg("").is_ok());
    assert!(check_cfg("\n\n# nothing\n").is_ok());
    assert!(check_cfg("adapter speed 500\n").is_ok());
}

#[test]
fn an_allowed_word_glued_to_something_else_is_refused() {
    for bad in [
        "haltx",
        "initialize",
        "init_reset",
        "resumed",
        "shutdown_now",
        "adapterx speed 5",
        "transports select swd",
        "mdwx 0 1",
        "mdw0 1",
        "echoes",
        "dump_images x 0 1",
        "dump_image_x x 0 1",
        "halt now",
        "init now",
        "resume 0x100",
        "shutdown 1",
    ] {
        assert!(check_cfg(bad).is_err(), "{bad}");
    }
}

#[test]
fn case_cannot_be_used_to_slip_past() {
    for bad in [
        "HALT",
        "Init",
        "FLASH erase_sector 0 0 0",
        "Mww 0 0",
        "SOURCE evil.cfg",
        "Adapter speed 5",
    ] {
        assert!(check_cfg(bad).is_err(), "{bad}");
    }
}

#[test]
fn separators_and_second_commands_cannot_smuggle_a_write() {
    for bad in [
        "halt;mww 0 0",
        "adapter speed 500; flash erase_sector 0 0 0",
        "adapter speed 500;flash erase_sector 0 0 0",
        "echo hi ; mww 0 0",
        "echo [mww 0 0]",
        "mdw [flash erase_sector 0 0 0]",
        "echo x [",
        "dump_image x 0 [expr 1]",
        "# comment; flash erase_sector 0 0 0",
        "# comment [flash erase_sector 0 0 0]",
        "init;",
        "adapter speed 500 \\",
        "echo hi \\\nmww 0 0",
        "echo ${x}",
        "echo $x",
        "echo {a}",
        "echo \"a\"",
        "echo `x`",
        "echo 'x'",
        "echo a\u{b}b",
        "echo a\rmww 0 0",
        "echo a\u{0}b",
        "echo caf\u{e9}",
        "init\u{a0}",
        "adapter\u{a0}speed 5",
    ] {
        assert!(check_cfg(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn the_source_line_must_be_exactly_the_one_allowed() {
    // Spaces at either end are trimmed, so the trailing-space line passes.
    assert!(check_cfg("source [find target/numicro.cfg]").is_ok());
    assert!(check_cfg("source [find target/numicro.cfg] ").is_ok());
    for bad in [
        "source  [find target/numicro.cfg]",
        "source [find target/numicro.cfg];halt",
        "source [find target/numicro.cfg] x",
        "source [find target/numicro.cfgx]",
        "source [find target/numicro.cfg",
        "source target/numicro.cfg",
        "source [find ../numicro.cfg]",
        "source -s [find target/numicro.cfg]",
    ] {
        assert!(check_cfg(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn nothing_that_resets_is_allowed_even_inside_an_allowed_command() {
    for bad in [
        "reset",
        "reset halt",
        "reset init",
        "adapter srst assert",
        "adapter assert srst",
        "adapter reset_config srst_only",
        "echo reset",
        "dump_image /out/RESET.bin 0 1",
        "transport select swd_reset",
    ] {
        assert!(check_cfg(bad).is_err(), "{bad}");
    }
}

#[test]
fn adapter_takes_only_driver_speed_serial_or_usb_with_a_value() {
    for ok in [
        "adapter driver cmsis-dap",
        "adapter speed 500",
        "adapter serial E6614103E7176A23",
        "adapter usb location 1-2",
        "\tadapter\tspeed\t500",
    ] {
        assert!(check_cfg(ok).is_ok(), "{ok:?}");
    }
    for bad in [
        "adapter",
        "adapter assert trst",
        "adapter deassert trst",
        "adapter assert",
        "adapter list",
        "adapter name",
        "adapter transports",
        "adapter gpio swdio 3",
        "adapter driver",
        "adapter speed",
        "adapter serial",
        "adapter usb",
        "adapter Driver cmsis-dap",
        "adapter SPEED 500",
        "adapter drivers cmsis-dap",
        "adapter speed_khz 500",
        "adapter driver_x cmsis-dap",
    ] {
        assert!(check_cfg(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn a_refused_line_is_shown_escaped_so_it_cannot_drive_the_terminal() {
    // An OSC title change, a bell and a clear-screen, in a refused line.
    let err = check_cfg("init\necho \u{1b}]0;owned\u{7}\u{1b}c\u{9b}2J\n").unwrap_err();
    assert_eq!(err.line_no, 2);
    let shown = err.to_string();
    assert!(!shown.chars().any(|c| c.is_control()), "{shown:?}");
    assert!(shown.contains("\\u{1b}"), "{shown}");
    assert!(shown.contains("\\u{7}"), "{shown}");
    assert!(shown.contains("\\u{9b}"), "{shown}");
}

#[test]
fn the_error_names_the_line_and_exits_2() {
    let err = check_cfg("init\nhalt\nflash erase_sector 0 0 0\nresume\n").unwrap_err();
    assert_eq!(err.line_no, 3);
    assert_eq!(err.line, "flash erase_sector 0 0 0");
    assert_eq!(err.exit_code(), 2);
    assert!(err.to_string().contains("flash erase_sector 0 0 0"));
    assert!(err.to_string().contains('3'));
}

#[test]
fn windows_line_endings_are_fine() {
    assert!(check_cfg("init\r\nhalt\r\nshutdown\r\n").is_ok());
    assert!(check_cfg("init\r\nmww 0 0\r\n").is_err());
}
