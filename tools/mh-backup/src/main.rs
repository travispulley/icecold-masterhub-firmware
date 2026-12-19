//! `mh-backup`: the safety gate for reading out a MasterHub's flash.
#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::{Parser, Subcommand};
use mh_backup::{check_cfg, split_update_file, verify_m032, write_new_file, VerifyArgs};

#[derive(Parser)]
#[command(
    version,
    about = "Judges a MasterHub flash backup and the OpenOCD command files used to take it, \
             and takes the application image out of the vendor's update file"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Refuse an OpenOCD command file that could write, erase or reset (exit 2 if refused)
    CheckCfg {
        /// The command file to check
        file: PathBuf,
    },
    /// Decide whether two reads of an M032 chip are a real, complete backup
    VerifyM032 {
        /// Directory of the first read (aprom.bin, ldrom.bin, maybe config.txt)
        #[arg(long)]
        read1: PathBuf,
        /// Directory of the second read
        #[arg(long)]
        read2: PathBuf,
        /// The vendor's application image
        #[arg(long)]
        vendor_image: PathBuf,
        /// The device serial, as ASCII
        #[arg(long)]
        serial: String,
        /// The loader CRC32 the Base reported, 8 hex digits
        #[arg(long, value_parser = parse_crc)]
        loader_crc: Option<u32>,
        /// Where to write the backup and MANIFEST.json
        #[arg(long)]
        out: PathBuf,
    },
    /// Check the vendor's update file and write its application image (exit 11 if a check fails)
    VendorImage {
        /// Cooler Master's update file for the unit
        update_file: PathBuf,
        /// Where to write the image; must not exist yet
        #[arg(long)]
        out: PathBuf,
    },
}

fn parse_crc(s: &str) -> Result<u32, String> {
    if s.len() == 8 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
        u32::from_str_radix(s, 16).map_err(|e| e.to_string())
    } else {
        Err("expected exactly 8 hex digits".to_string())
    }
}

/// Today's date in UTC as `YYYY-MM-DD`, from the system clock.
fn today_utc() -> Result<String, String> {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("the system clock is before 1970: {e}"))?
        .as_secs();
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    Ok(format!("{y:04}-{m:02}-{d:02}"))
}

/// Days since 1970-01-01 to a proleptic Gregorian date (the era-based
/// civil-from-days method).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

fn main() -> ExitCode {
    // A usage error exits 1, never 2: 2 means "command file refused".
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) if e.use_stderr() => {
            eprint!("{e}");
            return ExitCode::from(1);
        }
        Err(e) => e.exit(),
    };
    match cli.command {
        Command::CheckCfg { file } => {
            let text = match std::fs::read(&file) {
                Ok(bytes) => match String::from_utf8(bytes) {
                    Ok(t) => t,
                    Err(_) => {
                        eprintln!("refused: {} is not valid UTF-8", file.display());
                        return ExitCode::from(2);
                    }
                },
                Err(e) => {
                    eprintln!("cannot read {}: {e}", file.display());
                    return ExitCode::from(1);
                }
            };
            match check_cfg(&text) {
                Ok(()) => {
                    println!("ok: {} is on the allow list", file.display());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::from(e.exit_code() as u8)
                }
            }
        }
        Command::VerifyM032 {
            read1,
            read2,
            vendor_image,
            serial,
            loader_crc,
            out,
        } => {
            let date = match today_utc() {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::from(1);
                }
            };
            let args = VerifyArgs {
                read1,
                read2,
                vendor_image,
                serial,
                loader_crc,
                out,
                date,
            };
            match verify_m032(&args) {
                Ok(manifest) => {
                    print!("{}", manifest.summary());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::from(e.exit_code() as u8)
                }
            }
        }
        Command::VendorImage { update_file, out } => {
            let bytes = match std::fs::read(&update_file) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("cannot read {}: {e}", update_file.display());
                    return ExitCode::from(1);
                }
            };
            let file = match split_update_file(&bytes) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("{e}. Nothing was written.");
                    return ExitCode::from(e.exit_code() as u8);
                }
            };
            if let Err(e) = write_new_file(&out, file.image) {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    eprintln!(
                        "{} already exists; it is never overwritten. Nothing was written.",
                        out.display()
                    );
                } else {
                    eprintln!("cannot write {}: {e}", out.display());
                }
                return ExitCode::from(1);
            }
            println!("vendor image written: {}", out.display());
            println!("  identity {}", file.identity);
            println!("  length {} bytes", file.image.len());
            println!("  crc32 {:08x}", file.crc32);
            ExitCode::SUCCESS
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_from_days_knows_some_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        assert_eq!(civil_from_days(20_431), (2025, 12, 9));
        assert_eq!(civil_from_days(20_797), (2026, 12, 10));
    }

    #[test]
    fn crc_must_be_eight_hex_digits() {
        assert_eq!(parse_crc("deadBEEF"), Ok(0xdead_beef));
        assert!(parse_crc("dead").is_err());
        assert!(parse_crc("+eadbeef").is_err());
        assert!(parse_crc("0xdeadbe").is_err());
    }
}
