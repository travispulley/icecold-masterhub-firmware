use std::fs;
use std::path::{Path, PathBuf};

use mh_backup::{verify_m032, VerifyArgs, VerifyError};
use tempfile::TempDir;

const SERIAL: &str = "MH-0123456789";
const SERIAL_AT: usize = 0x14090;
const APROM_LEN: usize = 0x20000;
const LDROM_LEN: usize = 4096;
const LDROM_HEAD: [u8; 8] = [0xb8, 0x31, 0x00, 0x20, 0xf1, 0x00, 0x10, 0x00];

fn vendor_image() -> Vec<u8> {
    (0..1000u32).map(|i| (i * 7 + 3) as u8).collect()
}

fn good_aprom() -> Vec<u8> {
    let mut a = vec![0x5au8; APROM_LEN];
    let v = vendor_image();
    a[..v.len()].copy_from_slice(&v);
    a[SERIAL_AT..SERIAL_AT + SERIAL.len()].copy_from_slice(SERIAL.as_bytes());
    a
}

fn good_ldrom() -> Vec<u8> {
    let mut l = vec![0x11u8; LDROM_LEN];
    l[..8].copy_from_slice(&LDROM_HEAD);
    l
}

struct Fixture {
    _tmp: TempDir,
    read1: PathBuf,
    read2: PathBuf,
    vendor: PathBuf,
    out: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let read1 = tmp.path().join("read1");
        let read2 = tmp.path().join("read2");
        let out = tmp.path().join("out");
        for d in [&read1, &read2, &out] {
            fs::create_dir(d).unwrap();
        }
        let vendor = tmp.path().join("vendor.bin");
        fs::write(&vendor, vendor_image()).unwrap();
        for d in [&read1, &read2] {
            fs::write(d.join("aprom.bin"), good_aprom()).unwrap();
            fs::write(d.join("ldrom.bin"), good_ldrom()).unwrap();
            fs::write(d.join("config.txt"), "0xffffff7f 0x0001f000\n").unwrap();
        }
        Fixture {
            _tmp: tmp,
            read1,
            read2,
            vendor,
            out,
        }
    }

    fn args(&self) -> VerifyArgs {
        VerifyArgs {
            read1: self.read1.clone(),
            read2: self.read2.clone(),
            vendor_image: self.vendor.clone(),
            serial: SERIAL.to_string(),
            loader_crc: None,
            out: self.out.clone(),
            date: "2026-12-09".to_string(),
        }
    }

    fn out_is_empty(&self) -> bool {
        !self.out.exists() || fs::read_dir(&self.out).unwrap().next().is_none()
    }

    fn set_both(&self, name: &str, bytes: &[u8]) {
        for d in [&self.read1, &self.read2] {
            fs::write(d.join(name), bytes).unwrap();
        }
    }
}

fn code(e: &VerifyError) -> i32 {
    e.exit_code()
}

#[test]
fn a_good_backup_passes_and_writes_a_manifest() {
    let f = Fixture::new();
    let m = verify_m032(&f.args()).expect("good backup");
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(f.out.join("MANIFEST.json")).unwrap()).unwrap();
    for name in ["aprom.bin", "ldrom.bin", "config.txt"] {
        let entry = &json["files"][name];
        assert!(entry["sha256"].as_str().unwrap().len() == 64, "{name}");
        assert!(entry["size"].as_u64().unwrap() > 0, "{name}");
        assert_eq!(
            fs::read(f.out.join(name)).unwrap(),
            fs::read(f.read1.join(name)).unwrap()
        );
    }
    assert_eq!(json["files"]["aprom.bin"]["size"], APROM_LEN);
    assert_eq!(json["files"]["ldrom.bin"]["size"], LDROM_LEN);
    assert_eq!(json["serial"], SERIAL);
    assert_eq!(json["date"], "2026-12-09");
    assert_eq!(json["tool_version"], env!("CARGO_PKG_VERSION"));
    let crc = crc32fast::hash(&good_ldrom());
    assert_eq!(m.ldrom_crc32, crc);
    assert_eq!(json["ldrom_crc32"], format!("{crc:08x}"));
    assert!(!m.loader_crc_warning);
    assert!(json["loader_crc_reported"].is_null());
}

#[test]
fn the_sha256_is_the_real_one() {
    let f = Fixture::new();
    verify_m032(&f.args()).unwrap();
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(f.out.join("MANIFEST.json")).unwrap()).unwrap();
    use sha2::{Digest, Sha256};
    let want: String = Sha256::digest(good_ldrom())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(json["files"]["ldrom.bin"]["sha256"], want);
}

#[test]
fn a_backup_without_config_words_still_passes() {
    let f = Fixture::new();
    for d in [&f.read1, &f.read2] {
        fs::remove_file(d.join("config.txt")).unwrap();
    }
    verify_m032(&f.args()).unwrap();
    assert!(!f.out.join("config.txt").exists());
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(f.out.join("MANIFEST.json")).unwrap()).unwrap();
    assert!(json["files"].get("config.txt").is_none());
}

#[test]
fn reads_that_differ_fail_with_4() {
    let f = Fixture::new();
    let mut a = good_aprom();
    a[0x1234] ^= 1;
    fs::write(f.read2.join("aprom.bin"), a).unwrap();
    let e = verify_m032(&f.args()).unwrap_err();
    assert_eq!(code(&e), 4);
    let msg = e.to_string();
    assert!(msg.contains("aprom.bin"), "{msg}");
    assert!(msg.contains("0x1234") || msg.contains("4660"), "{msg}");
    assert!(f.out_is_empty());
}

#[test]
fn a_truncated_read_fails_with_9() {
    let f = Fixture::new();
    let mut a = good_aprom();
    a.truncate(0x1F000);
    f.set_both("aprom.bin", &a);
    let e = verify_m032(&f.args()).unwrap_err();
    assert_eq!(code(&e), 9);
    let msg = e.to_string();
    assert!(
        msg.contains("aprom.bin") && msg.contains("126976") && msg.contains("131072"),
        "{msg}"
    );
    assert!(f.out_is_empty());
}

#[test]
fn a_short_loader_fails_with_9() {
    for len in [1usize, 7, 2048, 4095] {
        let f = Fixture::new();
        f.set_both("ldrom.bin", &good_ldrom()[..len]);
        let e = verify_m032(&f.args()).unwrap_err();
        assert_eq!(code(&e), 9, "{len}");
        assert!(e.to_string().contains("ldrom.bin"));
        assert!(f.out_is_empty());
    }
}

#[test]
fn an_over_long_file_fails_with_9() {
    let f = Fixture::new();
    let mut a = good_aprom();
    a.push(0x5a);
    f.set_both("aprom.bin", &a);
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 9);
    let f = Fixture::new();
    let mut l = good_ldrom();
    l.push(0x11);
    f.set_both("ldrom.bin", &l);
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 9);
    assert!(f.out_is_empty());
}

#[test]
fn the_size_is_checked_in_both_reads() {
    for (dir, name) in [
        (1, "aprom.bin"),
        (2, "aprom.bin"),
        (1, "ldrom.bin"),
        (2, "ldrom.bin"),
    ] {
        let f = Fixture::new();
        let d = if dir == 1 { &f.read1 } else { &f.read2 };
        let mut b = fs::read(d.join(name)).unwrap();
        b.pop();
        fs::write(d.join(name), b).unwrap();
        let e = verify_m032(&f.args()).unwrap_err();
        assert_eq!(code(&e), 9, "{dir} {name}");
        assert!(f.out_is_empty());
    }
}

#[test]
fn a_wrong_size_beats_differing_reads_and_loses_to_a_missing_file() {
    let f = Fixture::new();
    let mut a = good_aprom();
    a[5] ^= 1;
    fs::write(f.read2.join("aprom.bin"), &a).unwrap();
    a.pop();
    fs::write(f.read1.join("aprom.bin"), &a).unwrap();
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 9);
    fs::remove_file(f.read1.join("ldrom.bin")).unwrap();
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 3);
}

#[test]
fn differing_config_words_fail_with_4() {
    let f = Fixture::new();
    fs::write(f.read2.join("config.txt"), "0xffffffff 0x0001f000\n").unwrap();
    let e = verify_m032(&f.args()).unwrap_err();
    assert_eq!(code(&e), 4);
    assert!(e.to_string().contains("config.txt"));
    assert!(f.out_is_empty());
}

#[test]
fn config_present_in_only_one_read_fails_with_3() {
    let f = Fixture::new();
    fs::remove_file(f.read2.join("config.txt")).unwrap();
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 3);
    assert!(f.out_is_empty());
}

#[test]
fn a_locked_chips_blanks_fail_with_5() {
    let f = Fixture::new();
    f.set_both("aprom.bin", &vec![0xff; APROM_LEN]);
    f.set_both("ldrom.bin", &vec![0xff; LDROM_LEN]);
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 5);
    assert!(f.out_is_empty());
}

#[test]
fn all_zero_and_one_blank_file_also_fail_with_5() {
    let f = Fixture::new();
    f.set_both("aprom.bin", &vec![0x00; APROM_LEN]);
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 5);
    let f = Fixture::new();
    f.set_both("ldrom.bin", &vec![0xff; LDROM_LEN]);
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 5);
    let f = Fixture::new();
    f.set_both("ldrom.bin", &vec![0x00; LDROM_LEN]);
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 5);
    assert!(f.out_is_empty());
}

#[test]
fn a_blank_that_is_one_byte_off_is_not_blank() {
    let f = Fixture::new();
    let mut l = vec![0xff; LDROM_LEN];
    l[100] = 0xfe;
    f.set_both("ldrom.bin", &l);
    // not blank, but not a vector table either
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 8);
}

#[test]
fn a_wrong_application_fails_with_6() {
    let f = Fixture::new();
    let mut a = good_aprom();
    a[999] ^= 0x80; // last byte of the vendor image
    f.set_both("aprom.bin", &a);
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 6);
    assert!(f.out_is_empty());
}

#[test]
fn a_wrong_application_names_the_first_offset_that_differs() {
    for at in [0usize, 0x123, 0x1ff, 0x200, 999] {
        let f = Fixture::new();
        let mut a = good_aprom();
        a[at] ^= 0x80;
        f.set_both("aprom.bin", &a);
        let e = verify_m032(&f.args()).unwrap_err();
        assert_eq!(code(&e), 6, "{e}");
        assert!(e.to_string().ends_with(&format!("offset {at:#x}")), "{e}");
        assert!(f.out_is_empty());
    }
}

#[test]
fn a_vendor_image_longer_than_aprom_fails_with_6() {
    let f = Fixture::new();
    fs::write(&f.vendor, vec![1u8; APROM_LEN + 1]).unwrap();
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 6);
    // Equal for all of aprom.bin, then longer: the difference is at its end.
    let f = Fixture::new();
    let mut v = good_aprom();
    v.push(0);
    fs::write(&f.vendor, &v).unwrap();
    let e = verify_m032(&f.args()).unwrap_err();
    assert_eq!(code(&e), 6, "{e}");
    assert!(
        e.to_string().ends_with(&format!("offset {APROM_LEN:#x}")),
        "{e}"
    );
}

#[test]
fn an_empty_or_missing_vendor_image_fails_with_3() {
    let f = Fixture::new();
    fs::write(&f.vendor, b"").unwrap();
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 3);
    fs::remove_file(&f.vendor).unwrap();
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 3);
    assert!(f.out_is_empty());
}

#[test]
fn a_missing_serial_fails_with_7() {
    let f = Fixture::new();
    let mut args = f.args();
    args.serial = "MH-9999999999".to_string();
    assert_eq!(code(&verify_m032(&args).unwrap_err()), 7);
    assert!(f.out_is_empty());
}

#[test]
fn the_serial_is_found_anywhere_in_aprom() {
    let f = Fixture::new();
    let mut a = good_aprom();
    a[SERIAL_AT..SERIAL_AT + SERIAL.len()].fill(0x5a);
    let tail = APROM_LEN - SERIAL.len();
    a[tail..].copy_from_slice(SERIAL.as_bytes());
    f.set_both("aprom.bin", &a);
    verify_m032(&f.args()).unwrap();
}

/// A vendor image that carries the serial at `at`, written into the fixture,
/// and an `aprom.bin` that starts with it and holds the serial nowhere else.
fn serial_inside_the_vendor_image(f: &Fixture, at: usize) -> Vec<u8> {
    let mut v = vendor_image();
    v[at..at + SERIAL.len()].copy_from_slice(SERIAL.as_bytes());
    fs::write(&f.vendor, &v).unwrap();
    let mut a = good_aprom();
    a[..v.len()].copy_from_slice(&v);
    a[SERIAL_AT..SERIAL_AT + SERIAL.len()].fill(0x5a);
    a
}

#[test]
fn a_serial_inside_the_vendor_image_does_not_count() {
    let f = Fixture::new();
    let a = serial_inside_the_vendor_image(&f, 100);
    f.set_both("aprom.bin", &a);
    let e = verify_m032(&f.args()).unwrap_err();
    assert_eq!(code(&e), 7, "{e}");
    assert!(f.out_is_empty());
}

#[test]
fn a_serial_that_starts_inside_the_vendor_image_does_not_count() {
    // The vendor image is 1000 bytes; the serial runs from 995 past its end.
    let f = Fixture::new();
    let mut a = good_aprom();
    a[SERIAL_AT..SERIAL_AT + SERIAL.len()].fill(0x5a);
    a[995..995 + SERIAL.len()].copy_from_slice(SERIAL.as_bytes());
    fs::write(&f.vendor, &a[..1000]).unwrap();
    f.set_both("aprom.bin", &a);
    let e = verify_m032(&f.args()).unwrap_err();
    assert_eq!(code(&e), 7, "{e}");
}

#[test]
fn a_serial_right_after_the_vendor_image_counts() {
    let f = Fixture::new();
    let mut a = serial_inside_the_vendor_image(&f, 100);
    a[1000..1000 + SERIAL.len()].copy_from_slice(SERIAL.as_bytes());
    f.set_both("aprom.bin", &a);
    verify_m032(&f.args()).expect("the serial just after the vendor image");
}

#[test]
fn an_empty_serial_is_refused_and_never_matches_everything() {
    let f = Fixture::new();
    let mut args = f.args();
    args.serial = String::new();
    let e = verify_m032(&args).unwrap_err();
    assert_ne!(code(&e), 0);
    assert!(f.out_is_empty());
}

#[test]
fn a_loader_that_is_not_code_fails_with_8() {
    let f = Fixture::new();
    let text: Vec<u8> = b"not a vector table"
        .iter()
        .cycle()
        .take(LDROM_LEN)
        .copied()
        .collect();
    f.set_both("ldrom.bin", &text);
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 8);
    assert!(f.out_is_empty());
}

/// An application whose first bytes are a plausible vector table, so that a
/// copy of its start would pass the loader's vector-table check (exit 8).
/// Writes the matching vendor image into the fixture as well.
fn aprom_that_starts_like_code(f: &Fixture) -> Vec<u8> {
    let mut a = good_aprom();
    a[..8].copy_from_slice(&LDROM_HEAD);
    fs::write(&f.vendor, &a[..1000]).unwrap();
    a
}

#[test]
fn a_loader_that_mirrors_the_application_fails_with_10() {
    let f = Fixture::new();
    let a = aprom_that_starts_like_code(&f);
    f.set_both("aprom.bin", &a);
    f.set_both("ldrom.bin", &a[..LDROM_LEN]);
    let e = verify_m032(&f.args()).unwrap_err();
    assert_eq!(code(&e), 10, "{e}");
    assert_eq!(
        e.to_string(),
        "the loader read is a copy of the application's first 4096 bytes: \
         the probe did not reach the loader flash"
    );
    assert!(f.out_is_empty());
}

#[test]
fn a_loader_that_shares_bytes_with_the_application_still_passes() {
    // Same vector-table head and the same first kilobyte, different after.
    let f = Fixture::new();
    let a = aprom_that_starts_like_code(&f);
    f.set_both("aprom.bin", &a);
    let mut l = a[..LDROM_LEN].to_vec();
    l[1024..].fill(0x11);
    f.set_both("ldrom.bin", &l);
    verify_m032(&f.args()).expect("a real loader may share bytes with the application");
    // One byte different, at the very end, is enough to not be a copy.
    let f = Fixture::new();
    let a = aprom_that_starts_like_code(&f);
    f.set_both("aprom.bin", &a);
    let mut l = a[..LDROM_LEN].to_vec();
    l[LDROM_LEN - 1] ^= 1;
    f.set_both("ldrom.bin", &l);
    verify_m032(&f.args()).expect("only an exact copy fails");
}

#[test]
fn vector_table_limits_are_enforced() {
    let cases: [([u8; 8], bool); 7] = [
        // sp = 0x2000_4000 (upper bound, inclusive), reset odd
        ([0x00, 0x40, 0x00, 0x20, 0x01, 0x01, 0x00, 0x00], true),
        // sp = 0x2000_0000 (lower bound, inclusive)
        ([0x00, 0x00, 0x00, 0x20, 0x01, 0x01, 0x00, 0x00], true),
        // sp = 0x2000_4001 (just over)
        ([0x01, 0x40, 0x00, 0x20, 0x01, 0x01, 0x00, 0x00], false),
        // sp = 0x1fff_ffff (just under)
        ([0xff, 0xff, 0xff, 0x1f, 0x01, 0x01, 0x00, 0x00], false),
        // reset address even
        ([0xb8, 0x31, 0x00, 0x20, 0xf0, 0x00, 0x10, 0x00], false),
        // a good sp (0x2000_31b8) written big-endian: read as little-endian it
        // is 0xb831_0020, far outside the range
        ([0x20, 0x00, 0x31, 0xb8, 0x00, 0x10, 0x00, 0xf1], false),
        // sp zero
        ([0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00, 0x00], false),
    ];
    for (head, ok) in cases {
        let f = Fixture::new();
        let mut l = good_ldrom();
        l[..8].copy_from_slice(&head);
        f.set_both("ldrom.bin", &l);
        let r = verify_m032(&f.args());
        match (ok, r) {
            (true, Ok(_)) => {}
            (false, Err(e)) => assert_eq!(code(&e), 8, "{head:02x?}"),
            (ok, r) => panic!("{head:02x?}: expected ok={ok}, got {r:?}"),
        }
    }
}

#[test]
fn a_missing_file_fails_with_3() {
    for (dir, name) in [
        (1, "aprom.bin"),
        (2, "aprom.bin"),
        (1, "ldrom.bin"),
        (2, "ldrom.bin"),
    ] {
        let f = Fixture::new();
        let d = if dir == 1 { &f.read1 } else { &f.read2 };
        fs::remove_file(d.join(name)).unwrap();
        let e = verify_m032(&f.args()).unwrap_err();
        assert_eq!(code(&e), 3, "{dir} {name}");
        assert!(e.to_string().contains(name));
        assert!(f.out_is_empty());
    }
}

#[test]
fn an_empty_file_fails_with_3() {
    for name in ["aprom.bin", "ldrom.bin", "config.txt"] {
        let f = Fixture::new();
        fs::write(f.read1.join(name), b"").unwrap();
        fs::write(f.read2.join(name), b"").unwrap();
        assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 3, "{name}");
        assert!(f.out_is_empty());
    }
}

#[test]
fn a_missing_read_directory_fails_with_3() {
    let f = Fixture::new();
    let mut args = f.args();
    args.read2 = f.read2.join("nope");
    assert_eq!(code(&verify_m032(&args).unwrap_err()), 3);
}

#[test]
fn a_directory_in_place_of_a_file_fails_closed() {
    let f = Fixture::new();
    fs::remove_file(f.read1.join("aprom.bin")).unwrap();
    fs::create_dir(f.read1.join("aprom.bin")).unwrap();
    assert_ne!(code(&verify_m032(&f.args()).unwrap_err()), 0);
    assert!(f.out_is_empty());
}

#[test]
fn nothing_is_written_on_failure() {
    type Break = Box<dyn Fn(&Fixture)>;
    let cases: Vec<(i32, Break)> = vec![
        (
            3,
            Box::new(|f| fs::remove_file(f.read1.join("ldrom.bin")).unwrap()),
        ),
        (
            4,
            Box::new(|f| {
                let mut a = good_aprom();
                a[5] ^= 1;
                fs::write(f.read2.join("aprom.bin"), a).unwrap();
            }),
        ),
        (
            5,
            Box::new(|f| {
                f.set_both("aprom.bin", &vec![0xff; APROM_LEN]);
                f.set_both("ldrom.bin", &vec![0xff; LDROM_LEN]);
            }),
        ),
        (
            6,
            Box::new(|f| {
                let mut a = good_aprom();
                a[0] ^= 1;
                f.set_both("aprom.bin", &a);
            }),
        ),
        (
            7,
            Box::new(|f| {
                let mut a = good_aprom();
                a[SERIAL_AT] ^= 1;
                f.set_both("aprom.bin", &a);
            }),
        ),
        (
            8,
            Box::new(|f| f.set_both("ldrom.bin", &vec![0x41; LDROM_LEN])),
        ),
        (
            10,
            Box::new(|f| {
                let a = aprom_that_starts_like_code(f);
                f.set_both("aprom.bin", &a);
                f.set_both("ldrom.bin", &a[..LDROM_LEN]);
            }),
        ),
    ];
    for (want, brk) in cases {
        let f = Fixture::new();
        brk(&f);
        let e = verify_m032(&f.args()).unwrap_err();
        assert_eq!(code(&e), want);
        assert!(f.out_is_empty(), "exit {want} left something in --out");
    }
}

#[test]
fn nothing_is_created_when_out_does_not_exist_and_a_check_fails() {
    let f = Fixture::new();
    let mut args = f.args();
    args.out = f.out.join("not-yet");
    let mut a = good_aprom();
    a[SERIAL_AT] ^= 1;
    f.set_both("aprom.bin", &a);
    assert_eq!(code(&verify_m032(&args).unwrap_err()), 7);
    assert!(!args.out.exists());
}

#[test]
fn the_checks_run_in_the_documented_order() {
    // blank AND differing reads: 4 comes before 5
    let f = Fixture::new();
    fs::write(f.read1.join("aprom.bin"), vec![0xff; APROM_LEN]).unwrap();
    fs::write(f.read2.join("aprom.bin"), vec![0x00; APROM_LEN]).unwrap();
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 4);
    // blank aprom AND wrong application: 5 before 6; and a missing file beats both
    let f = Fixture::new();
    f.set_both("aprom.bin", &vec![0xff; APROM_LEN]);
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 5);
    // wrong application AND no serial: 6 before 7
    let f = Fixture::new();
    f.set_both("aprom.bin", &vec![0x5a; APROM_LEN]);
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 6);
    // no serial AND a loader that is not code: 7 before 8
    let f = Fixture::new();
    let mut a = good_aprom();
    a[SERIAL_AT] ^= 1;
    f.set_both("aprom.bin", &a);
    f.set_both("ldrom.bin", &vec![0x41; LDROM_LEN]);
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 7);
    // a loader that mirrors the application AND is not code: 8 before 10
    let f = Fixture::new();
    f.set_both("ldrom.bin", &good_aprom()[..LDROM_LEN]);
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 8);
    // no serial AND a mirrored loader that looks like code: 7 before 10
    let f = Fixture::new();
    let mut a = aprom_that_starts_like_code(&f);
    a[SERIAL_AT] ^= 1;
    f.set_both("aprom.bin", &a);
    f.set_both("ldrom.bin", &a[..LDROM_LEN]);
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 7);
    // missing file AND differing reads: 3 first
    let f = Fixture::new();
    let mut a = good_aprom();
    a[5] ^= 1;
    fs::write(f.read2.join("aprom.bin"), a).unwrap();
    fs::remove_file(f.read1.join("ldrom.bin")).unwrap();
    assert_eq!(code(&verify_m032(&f.args()).unwrap_err()), 3);
}

#[test]
fn a_loader_crc_mismatch_warns_but_passes() {
    let f = Fixture::new();
    let real = crc32fast::hash(&good_ldrom());
    let mut args = f.args();
    args.loader_crc = Some(real ^ 1);
    let m = verify_m032(&args).expect("a mismatch is a warning, not a failure");
    assert!(m.loader_crc_warning);
    assert!(m
        .summary()
        .contains("WARNING: loader checksum differs from what the Base reported"));
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(f.out.join("MANIFEST.json")).unwrap()).unwrap();
    assert_eq!(json["ldrom_crc32"], format!("{real:08x}"));
    assert_eq!(json["loader_crc_reported"], format!("{:08x}", real ^ 1));
    assert_eq!(json["loader_crc_matches"], false);
}

#[test]
fn a_matching_loader_crc_does_not_warn() {
    let f = Fixture::new();
    let real = crc32fast::hash(&good_ldrom());
    let mut args = f.args();
    args.loader_crc = Some(real);
    let m = verify_m032(&args).unwrap();
    assert!(!m.loader_crc_warning);
    assert!(!m.summary().contains("WARNING"));
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(f.out.join("MANIFEST.json")).unwrap()).unwrap();
    assert_eq!(json["loader_crc_reported"], format!("{real:08x}"));
    assert_eq!(json["loader_crc_matches"], true);
}

#[test]
fn an_existing_backup_in_out_is_never_overwritten() {
    let f = Fixture::new();
    fs::write(f.out.join("aprom.bin"), b"precious").unwrap();
    let e = verify_m032(&f.args()).unwrap_err();
    assert_ne!(code(&e), 0);
    assert_eq!(fs::read(f.out.join("aprom.bin")).unwrap(), b"precious");
    assert!(!f.out.join("MANIFEST.json").exists());
}

#[test]
fn out_is_created_when_absent() {
    let f = Fixture::new();
    let mut args = f.args();
    args.out = f.out.join("deep").join("new");
    verify_m032(&args).unwrap();
    assert!(Path::new(&args.out).join("MANIFEST.json").exists());
}

#[test]
fn exit_codes_match_the_brief() {
    use mh_backup::VerifyError as E;
    assert_eq!(
        E::Missing {
            path: "x".into(),
            what: "missing"
        }
        .exit_code(),
        3
    );
    assert_eq!(
        E::Differ {
            name: "aprom.bin".into(),
            offset: 0
        }
        .exit_code(),
        4
    );
    assert_eq!(
        E::Blank {
            name: "aprom.bin".into()
        }
        .exit_code(),
        5
    );
    assert_eq!(E::WrongApplication { offset: 0 }.exit_code(), 6);
    assert_eq!(E::SerialNotFound { serial: "s".into() }.exit_code(), 7);
    assert_eq!(E::BadLoader { reason: "r".into() }.exit_code(), 8);
    assert_eq!(E::BadArgs("x".into()).exit_code(), 1);
    assert_eq!(E::Io("x".into()).exit_code(), 1);
    assert_eq!(
        E::BadSize {
            name: "aprom.bin".into(),
            found: 1,
            expected: 2
        }
        .exit_code(),
        9
    );
}

// ---- one read presented as two ----

#[cfg(unix)]
mod aliasing {
    use super::*;
    use std::os::unix::fs::symlink;

    fn refused(f: &Fixture, args: &VerifyArgs, needle: &str) {
        let e = verify_m032(args).unwrap_err();
        assert_eq!(code(&e), 1, "{e}");
        assert!(e.to_string().contains(needle), "{e}");
        assert!(f.out_is_empty(), "something was written to --out");
    }

    #[test]
    fn the_same_directory_twice_is_refused() {
        let f = Fixture::new();
        let mut args = f.args();
        args.read2 = f.read1.clone();
        refused(&f, &args, "same directory");
    }

    #[test]
    fn the_same_directory_spelled_differently_is_refused() {
        let f = Fixture::new();
        let mut args = f.args();
        args.read2 = f.read1.join("..").join("read1").join(".");
        refused(&f, &args, "same directory");
    }

    #[test]
    fn a_symlink_to_the_other_read_is_refused() {
        let f = Fixture::new();
        let link = f.read2.parent().unwrap().join("link");
        symlink(&f.read1, &link).unwrap();
        let mut args = f.args();
        args.read2 = link;
        refused(&f, &args, "same directory");
    }

    #[test]
    fn the_same_directory_is_refused_before_missing_files_are_reported() {
        let f = Fixture::new();
        fs::remove_file(f.read1.join("aprom.bin")).unwrap();
        let mut args = f.args();
        args.read2 = f.read1.clone();
        refused(&f, &args, "same directory");
    }

    #[test]
    fn the_vendor_image_may_not_be_a_read_file() {
        let f = Fixture::new();
        let mut args = f.args();
        args.vendor_image = f.read1.join("aprom.bin");
        refused(&f, &args, "same file");
        args.vendor_image = f.read2.join("aprom.bin");
        refused(&f, &args, "same file");
    }

    #[test]
    fn hard_links_between_the_reads_are_refused() {
        for name in ["aprom.bin", "ldrom.bin", "config.txt"] {
            let f = Fixture::new();
            fs::remove_file(f.read2.join(name)).unwrap();
            fs::hard_link(f.read1.join(name), f.read2.join(name)).unwrap();
            refused(&f, &f.args(), "same file");
        }
    }

    #[test]
    fn a_symlinked_file_is_the_same_file() {
        let f = Fixture::new();
        fs::remove_file(f.read2.join("aprom.bin")).unwrap();
        symlink(f.read1.join("aprom.bin"), f.read2.join("aprom.bin")).unwrap();
        refused(&f, &f.args(), "same file");
    }

    #[test]
    fn a_hard_linked_vendor_image_is_refused() {
        let f = Fixture::new();
        fs::remove_file(&f.vendor).unwrap();
        fs::hard_link(f.read1.join("ldrom.bin"), &f.vendor).unwrap();
        refused(&f, &f.args(), "same file");
    }

    #[test]
    fn out_inside_a_read_directory_is_refused() {
        let f = Fixture::new();
        for r in [&f.read1, &f.read2] {
            let mut args = f.args();
            args.out = r.join("sub");
            let e = verify_m032(&args).unwrap_err();
            assert_eq!(code(&e), 1, "{e}");
            assert!(e.to_string().contains("--out"), "{e}");
            assert!(
                !r.join("sub").exists(),
                "a directory was created inside a read"
            );
            // a deeper, not yet existing path
            args.out = r.join("a").join("b");
            assert_eq!(code(&verify_m032(&args).unwrap_err()), 1);
            assert!(!r.join("a").exists());
            // an existing empty directory inside, and the read directory itself
            fs::create_dir(r.join("empty")).unwrap();
            args.out = r.join("empty");
            assert_eq!(code(&verify_m032(&args).unwrap_err()), 1);
            args.out = r.clone();
            assert_eq!(code(&verify_m032(&args).unwrap_err()), 1);
            fs::remove_dir(r.join("empty")).unwrap();
        }
    }

    #[test]
    fn out_reaching_a_read_directory_through_a_symlink_or_dotdot_is_refused() {
        let f = Fixture::new();
        let link = f.out.join("..").join("to-read1");
        symlink(&f.read1, &link).unwrap();
        let mut args = f.args();
        args.out = link.join("sub");
        assert_eq!(code(&verify_m032(&args).unwrap_err()), 1);
        assert!(!f.read1.join("sub").exists());
        args.out = f.read1.join("not-yet").join("..").join("sub");
        assert_eq!(code(&verify_m032(&args).unwrap_err()), 1);
        assert!(!f.read1.join("not-yet").exists());
        assert!(!f.read1.join("sub").exists());
    }

    #[test]
    fn two_real_reads_and_an_out_beside_them_still_pass() {
        let f = Fixture::new();
        let mut args = f.args();
        args.out = f.read1.parent().unwrap().join("out2").join("deeper");
        verify_m032(&args).unwrap();
    }

    #[test]
    fn exit_code_for_the_aliasing_errors_is_1() {
        assert_eq!(
            mh_backup::VerifyError::BadArgs("same directory".into()).exit_code(),
            1
        );
    }
}
