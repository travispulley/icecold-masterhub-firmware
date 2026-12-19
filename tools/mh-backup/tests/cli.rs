//! The binary's exit codes, end to end.
use std::fs;
use std::process::{Command, Output};

use tempfile::TempDir;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_mh-backup"))
}

fn code(o: &Output) -> i32 {
    o.status.code().expect("exited normally")
}

#[test]
fn check_cfg_exits_0_on_a_good_file_and_2_with_the_line_on_a_bad_one() {
    let tmp = TempDir::new().unwrap();
    let good = tmp.path().join("good.cfg");
    fs::write(&good, "adapter speed 500\ninit\nhalt\nresume\nshutdown\n").unwrap();
    let o = bin().arg("check-cfg").arg(&good).output().unwrap();
    assert_eq!(code(&o), 0);

    let bad = tmp.path().join("bad.cfg");
    fs::write(&bad, "init\nflash erase_sector 0 0 last\n").unwrap();
    let o = bin().arg("check-cfg").arg(&bad).output().unwrap();
    assert_eq!(code(&o), 2);
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("flash erase_sector 0 0 last"), "{err}");
}

#[test]
fn check_cfg_never_sends_a_refused_lines_control_bytes_to_the_terminal() {
    let tmp = TempDir::new().unwrap();
    let bad = tmp.path().join("bad.cfg");
    fs::write(&bad, "init\necho \x1b]0;owned\x07\x1b[2J\r\n").unwrap();
    let o = bin().arg("check-cfg").arg(&bad).output().unwrap();
    assert_eq!(code(&o), 2);
    for (name, stream) in [("stdout", &o.stdout), ("stderr", &o.stderr)] {
        assert!(
            !stream.iter().any(|&b| b.is_ascii_control() && b != b'\n'),
            "{name}: {}",
            String::from_utf8_lossy(stream)
        );
    }
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("\\u{1b}"), "{err}");
}

#[test]
fn check_cfg_refuses_a_file_that_is_not_utf8() {
    let tmp = TempDir::new().unwrap();
    let f = tmp.path().join("x.cfg");
    fs::write(&f, b"init\n\xff\xfe\n").unwrap();
    assert_eq!(code(&bin().arg("check-cfg").arg(&f).output().unwrap()), 2);
}

#[test]
fn check_cfg_on_an_unreadable_file_is_not_a_pass() {
    let tmp = TempDir::new().unwrap();
    let o = bin()
        .arg("check-cfg")
        .arg(tmp.path().join("nope.cfg"))
        .output()
        .unwrap();
    assert_eq!(code(&o), 1);
}

#[test]
fn a_usage_error_is_exit_1_never_2() {
    assert_eq!(code(&bin().arg("check-cfg").output().unwrap()), 1);
    assert_eq!(code(&bin().arg("verify-m032").output().unwrap()), 1);
    assert_eq!(code(&bin().arg("vendor-image").output().unwrap()), 1);
    assert_eq!(
        code(&bin().args(["vendor-image", "x.sys"]).output().unwrap()),
        1
    );
    assert_eq!(code(&bin().arg("nonsense").output().unwrap()), 1);
}

/// A synthetic update file: identity padded to 28 bytes, length, CRC32, image.
fn update_file(image: &[u8], crc: u32) -> Vec<u8> {
    let mut f = b"Example Unit E000           ".to_vec();
    assert_eq!(f.len(), 28);
    f.extend_from_slice(&(image.len() as u32).to_le_bytes());
    f.extend_from_slice(&crc.to_le_bytes());
    f.extend_from_slice(image);
    f
}

fn test_image() -> Vec<u8> {
    (0..500u32).map(|i| (i * 3 + 1) as u8).collect()
}

#[test]
fn vendor_image_exits_0_writes_exactly_the_image_and_prints_its_crc() {
    let tmp = TempDir::new().unwrap();
    let img = test_image();
    let crc = crc32fast::hash(&img);
    let sys = tmp.path().join("update.sys");
    fs::write(&sys, update_file(&img, crc)).unwrap();
    let out = tmp.path().join("image.bin");
    let o = bin()
        .arg("vendor-image")
        .arg(&sys)
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(code(&o), 0, "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(fs::read(&out).unwrap(), img);
    let stdout = String::from_utf8_lossy(&o.stdout);
    assert!(stdout.contains("identity Example Unit E000\n"), "{stdout}");
    assert!(stdout.contains("length 500 bytes"), "{stdout}");
    assert!(stdout.contains(&format!("crc32 {crc:08x}\n")), "{stdout}");
}

#[test]
fn vendor_image_exits_11_and_writes_nothing_on_a_wrong_crc() {
    let tmp = TempDir::new().unwrap();
    let img = test_image();
    let sys = tmp.path().join("update.sys");
    fs::write(&sys, update_file(&img, crc32fast::hash(&img) ^ 0x8000_0000)).unwrap();
    let out = tmp.path().join("image.bin");
    let o = bin()
        .arg("vendor-image")
        .arg(&sys)
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(code(&o), 11, "{}", String::from_utf8_lossy(&o.stderr));
    assert!(!out.exists(), "--out was written");
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("CRC32"), "{err}");
}

#[test]
fn vendor_image_exits_1_and_keeps_an_existing_out() {
    let tmp = TempDir::new().unwrap();
    let img = test_image();
    let sys = tmp.path().join("update.sys");
    fs::write(&sys, update_file(&img, crc32fast::hash(&img))).unwrap();
    let out = tmp.path().join("image.bin");
    fs::write(&out, b"already here").unwrap();
    let o = bin()
        .arg("vendor-image")
        .arg(&sys)
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(code(&o), 1, "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(fs::read(&out).unwrap(), b"already here");
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("already exists"), "{err}");
}

#[test]
fn vendor_image_on_a_missing_update_file_is_exit_1() {
    let tmp = TempDir::new().unwrap();
    let out = tmp.path().join("image.bin");
    let o = bin()
        .arg("vendor-image")
        .arg(tmp.path().join("nope.sys"))
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(code(&o), 1);
    assert!(!out.exists());
}

fn verify_cmd(tmp: &TempDir) -> Command {
    let mut c = bin();
    c.arg("verify-m032")
        .arg("--read1")
        .arg(tmp.path().join("r1"))
        .arg("--read2")
        .arg(tmp.path().join("r2"))
        .arg("--vendor-image")
        .arg(tmp.path().join("vendor.bin"))
        .arg("--serial")
        .arg("SER123")
        .arg("--out")
        .arg(tmp.path().join("out"));
    c
}

fn setup(tmp: &TempDir) {
    let mut aprom = vec![7u8; 0x20000];
    aprom[0x100..0x106].copy_from_slice(b"SER123");
    let mut ldrom = vec![1u8; 0x1000];
    ldrom[..8].copy_from_slice(&[0xb8, 0x31, 0x00, 0x20, 0xf1, 0x00, 0x10, 0x00]);
    fs::write(tmp.path().join("vendor.bin"), &aprom[..64]).unwrap();
    for r in ["r1", "r2"] {
        let d = tmp.path().join(r);
        fs::create_dir(&d).unwrap();
        fs::write(d.join("aprom.bin"), &aprom).unwrap();
        fs::write(d.join("ldrom.bin"), &ldrom).unwrap();
    }
}

#[test]
fn verify_m032_exits_0_and_prints_the_warning_on_a_loader_crc_mismatch() {
    let tmp = TempDir::new().unwrap();
    setup(&tmp);
    let o = verify_cmd(&tmp)
        .args(["--loader-crc", "00000000"])
        .output()
        .unwrap();
    assert_eq!(code(&o), 0, "{}", String::from_utf8_lossy(&o.stderr));
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.contains("WARNING: loader checksum differs from what the Base reported"),
        "{out}"
    );
    let manifest = fs::read_to_string(tmp.path().join("out/MANIFEST.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    let date = json["date"].as_str().unwrap();
    assert_eq!(date.len(), 10, "{date}");
    assert!(date.starts_with("20"), "{date}");
}

#[test]
fn verify_m032_exit_codes_come_through_the_process() {
    for (code_want, name, mutate) in [
        (3, "missing", 0u8),
        (4, "differ", 1),
        (5, "blank", 2),
        (6, "wrong app", 3),
        (7, "no serial", 4),
        (8, "bad loader", 5),
        (9, "bad size", 6),
        (10, "mirrored loader", 7),
    ] {
        let tmp = TempDir::new().unwrap();
        setup(&tmp);
        let r1 = tmp.path().join("r1");
        let r2 = tmp.path().join("r2");
        match mutate {
            0 => fs::remove_file(r1.join("aprom.bin")).unwrap(),
            1 => {
                let mut a = fs::read(r2.join("aprom.bin")).unwrap();
                a[5] ^= 1;
                fs::write(r2.join("aprom.bin"), a).unwrap();
            }
            2 => {
                for d in [&r1, &r2] {
                    fs::write(d.join("aprom.bin"), vec![0xff; 0x20000]).unwrap();
                }
            }
            3 => {
                fs::write(tmp.path().join("vendor.bin"), b"something else").unwrap();
            }
            4 => {
                for d in [&r1, &r2] {
                    let mut a = fs::read(d.join("aprom.bin")).unwrap();
                    a[0x100] ^= 1;
                    fs::write(d.join("aprom.bin"), a).unwrap();
                }
            }
            5 => {
                for d in [&r1, &r2] {
                    fs::write(d.join("ldrom.bin"), vec![0x41u8; 0x1000]).unwrap();
                }
            }
            7 => {
                // The loader read is the application's first 4 KB, vector table and all.
                let mut a = fs::read(r1.join("aprom.bin")).unwrap();
                a[..8].copy_from_slice(&[0xb8, 0x31, 0x00, 0x20, 0xf1, 0x00, 0x10, 0x00]);
                fs::write(tmp.path().join("vendor.bin"), &a[..64]).unwrap();
                for d in [&r1, &r2] {
                    fs::write(d.join("aprom.bin"), &a).unwrap();
                    fs::write(d.join("ldrom.bin"), &a[..0x1000]).unwrap();
                }
            }
            _ => {
                for d in [&r1, &r2] {
                    fs::write(d.join("aprom.bin"), vec![7u8; 0x1F000]).unwrap();
                }
            }
        }
        let o = verify_cmd(&tmp).output().unwrap();
        assert_eq!(
            code(&o),
            code_want,
            "{name}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        assert!(
            !tmp.path().join("out").exists(),
            "{name}: --out was created"
        );
    }
}

#[test]
fn a_bad_loader_crc_argument_is_a_usage_error() {
    let tmp = TempDir::new().unwrap();
    setup(&tmp);
    let o = verify_cmd(&tmp)
        .args(["--loader-crc", "xyz"])
        .output()
        .unwrap();
    assert_eq!(code(&o), 1);
    assert!(!tmp.path().join("out").exists());
}

#[test]
fn the_same_directory_for_both_reads_is_exit_1_and_writes_nothing() {
    let tmp = TempDir::new().unwrap();
    setup(&tmp);
    let o = bin()
        .arg("verify-m032")
        .arg("--read1")
        .arg(tmp.path().join("r1"))
        .arg("--read2")
        .arg(tmp.path().join("r1"))
        .arg("--vendor-image")
        .arg(tmp.path().join("vendor.bin"))
        .arg("--serial")
        .arg("SER123")
        .arg("--out")
        .arg(tmp.path().join("out"))
        .output()
        .unwrap();
    assert_eq!(code(&o), 1);
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("same directory"), "{err}");
    assert!(!tmp.path().join("out").exists());
}

#[test]
fn vendor_image_with_a_missing_parent_directory_is_exit_1_and_creates_nothing() {
    let tmp = TempDir::new().unwrap();
    let img = test_image();
    let sys = tmp.path().join("update.sys");
    fs::write(&sys, update_file(&img, crc32fast::hash(&img))).unwrap();
    let parent = tmp.path().join("no-such-dir");
    let out = parent.join("image.bin");
    let o = bin()
        .arg("vendor-image")
        .arg(&sys)
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(code(&o), 1, "{}", String::from_utf8_lossy(&o.stderr));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("cannot write"), "{err}");
    assert!(!parent.exists(), "the parent directory was created");
}

#[cfg(unix)]
#[test]
fn a_vendor_image_that_is_a_symlink_to_a_read_file_is_exit_1_and_writes_nothing() {
    // The two paths are in different directories; only the inode is shared.
    let tmp = TempDir::new().unwrap();
    setup(&tmp);
    let vendor = tmp.path().join("vendor.bin");
    fs::remove_file(&vendor).unwrap();
    std::os::unix::fs::symlink(tmp.path().join("r1/aprom.bin"), &vendor).unwrap();
    let o = verify_cmd(&tmp).output().unwrap();
    assert_eq!(code(&o), 1, "{}", String::from_utf8_lossy(&o.stderr));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("same file"), "{err}");
    assert!(err.contains("--read1 aprom.bin"), "{err}");
    assert!(err.contains("--vendor-image"), "{err}");
    // Both paths are named, each beside its own label.
    let first = tmp.path().join("r1/aprom.bin");
    let second = tmp.path().join("vendor.bin");
    assert!(
        err.contains(&format!("--read1 aprom.bin ({})", first.display())),
        "{err}"
    );
    assert!(
        err.contains(&format!("--vendor-image ({})", second.display())),
        "{err}"
    );
    assert!(!err.contains("two reads are needed"), "{err}");
    assert!(!tmp.path().join("out").exists());
}

#[test]
fn an_empty_update_file_argument_gives_clap_a_value_is_required() {
    // What `vendor-image "$UPDATE_FILE"` does when the variable is empty: the
    // backup procedure (step 1e) quotes this message.
    let tmp = TempDir::new().unwrap();
    let out = tmp.path().join("image.bin");
    let o = bin()
        .args(["vendor-image", ""])
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(code(&o), 1);
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("error: a value is required for '<UPDATE_FILE>'"),
        "{err}"
    );
    assert!(!out.exists());
}
