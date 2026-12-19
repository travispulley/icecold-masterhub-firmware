//! Decide whether two reads of a Nuvoton M032 chip are a real, complete backup.
//!
//! Two identical reads prove nothing on their own: a read-locked chip can
//! answer every read with blank bytes and no error. So the checks run in a
//! fixed order, each with its own exit code, and only when all of them pass is
//! anything written to the output directory.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// The chip's SRAM, which a sane initial stack pointer must point into.
const SP_RANGE: std::ops::RangeInclusive<u32> = 0x2000_0000..=0x2000_4000;

/// Size of the application flash (APROM) of the M032LE3AE, in bytes.
pub const APROM_SIZE: usize = 0x2_0000;
/// Size of the loader flash (LDROM) of the M032LE3AE, in bytes.
pub const LDROM_SIZE: usize = 0x1000;

/// What `verify_m032` is asked to judge.
#[derive(Debug, Clone)]
pub struct VerifyArgs {
    /// Directory holding the first read: `aprom.bin`, `ldrom.bin`, maybe `config.txt`.
    pub read1: PathBuf,
    /// Directory holding the second read.
    pub read2: PathBuf,
    /// The vendor's application image; the start of `aprom.bin` must equal it.
    pub vendor_image: PathBuf,
    /// The device serial, searched for as raw ASCII bytes in `aprom.bin`
    /// after the vendor image.
    pub serial: String,
    /// The loader checksum the Base reported, if the person has it.
    pub loader_crc: Option<u32>,
    /// Where the backup goes. Written only when every check passes.
    pub out: PathBuf,
    /// The date for the manifest. The caller supplies it, so this stays testable.
    pub date: String,
}

/// One backed-up file as the manifest lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestFile {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

/// What `MANIFEST.json` says about a backup that passed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub tool_version: String,
    pub date: String,
    pub serial: String,
    pub files: Vec<ManifestFile>,
    pub vendor_image_sha256: String,
    /// CRC32 of `ldrom.bin`.
    pub ldrom_crc32: u32,
    /// The loader checksum the Base reported, if given.
    pub loader_crc_reported: Option<u32>,
    /// True when a reported checksum was given and differs from `ldrom_crc32`.
    pub loader_crc_warning: bool,
}

impl Manifest {
    /// The manifest as the JSON written to `MANIFEST.json`.
    pub fn to_json(&self) -> Value {
        let files: serde_json::Map<String, Value> = self
            .files
            .iter()
            .map(|f| {
                (
                    f.name.clone(),
                    json!({ "size": f.size, "sha256": f.sha256 }),
                )
            })
            .collect();
        json!({
            "tool": "mh-backup",
            "tool_version": self.tool_version,
            "date": self.date,
            "serial": self.serial,
            "files": files,
            "vendor_image_sha256": self.vendor_image_sha256,
            "ldrom_crc32": format!("{:08x}", self.ldrom_crc32),
            "loader_crc_reported": self.loader_crc_reported.map(|c| format!("{c:08x}")),
            "loader_crc_matches": self.loader_crc_reported.map(|c| c == self.ldrom_crc32),
        })
    }

    /// The text printed on success, warning included.
    pub fn summary(&self) -> String {
        let mut s = format!("backup verified: serial {} on {}\n", self.serial, self.date);
        for f in &self.files {
            s.push_str(&format!(
                "  {}  {} bytes  sha256 {}\n",
                f.name, f.size, f.sha256
            ));
        }
        s.push_str(&format!("  loader crc32 {:08x}\n", self.ldrom_crc32));
        if self.loader_crc_warning {
            let reported = self.loader_crc_reported.unwrap_or_default();
            s.push_str(&format!(
                "WARNING: loader checksum differs from what the Base reported ({:08x} reported, {:08x} read)\n",
                reported, self.ldrom_crc32
            ));
        }
        s
    }
}

/// Why a backup was not accepted. Each kind has its own exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyError {
    /// A file is missing or empty (exit 3).
    Missing { path: String, what: &'static str },
    /// A file is not the size of the flash it was read from (exit 9).
    BadSize {
        name: String,
        found: usize,
        expected: usize,
    },
    /// The two reads differ (exit 4).
    Differ { name: String, offset: usize },
    /// `aprom.bin` or `ldrom.bin` is blank (exit 5).
    Blank { name: String },
    /// `aprom.bin` does not start with the vendor image (exit 6). `offset` is
    /// the first byte that differs, or the length of `aprom.bin` if the vendor
    /// image is longer and matches all of it.
    WrongApplication { offset: usize },
    /// The serial is not in `aprom.bin` after the vendor image (exit 7).
    SerialNotFound { serial: String },
    /// `ldrom.bin` does not start with a plausible vector table (exit 8).
    BadLoader { reason: String },
    /// `ldrom.bin` is a copy of the first 4096 bytes of `aprom.bin` (exit 10):
    /// the read reached the application again, not the loader flash.
    LoaderMirrorsApplication,
    /// The arguments cannot be used (exit 1).
    BadArgs(String),
    /// A file could not be read or written (exit 1).
    Io(String),
}

impl VerifyError {
    /// The process exit code for this failure.
    pub fn exit_code(&self) -> i32 {
        match self {
            VerifyError::Missing { .. } => 3,
            VerifyError::Differ { .. } => 4,
            VerifyError::BadSize { .. } => 9,
            VerifyError::Blank { .. } => 5,
            VerifyError::WrongApplication { .. } => 6,
            VerifyError::SerialNotFound { .. } => 7,
            VerifyError::BadLoader { .. } => 8,
            VerifyError::LoaderMirrorsApplication => 10,
            VerifyError::BadArgs(_) | VerifyError::Io(_) => 1,
        }
    }
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VerifyError::Missing { path, what } => write!(f, "file is {what}: {path}"),
            VerifyError::Differ { name, offset } => write!(
                f,
                "the two reads differ: {name} first differs at offset {offset:#x}"
            ),
            VerifyError::BadSize { name, found, expected } => write!(
                f,
                "{name} is {found} bytes; expected exactly {expected} bytes (a short or long read is not a backup)"
            ),
            VerifyError::Blank { name } => write!(
                f,
                "{name} is blank (all 0xff or all 0x00): the chip may be read-locked"
            ),
            VerifyError::WrongApplication { offset } => write!(
                f,
                "aprom.bin does not start with the vendor image, byte for byte: \
                 the first difference is at offset {offset:#x}"
            ),
            VerifyError::SerialNotFound { serial } => {
                write!(
                    f,
                    "serial {serial:?} not found in aprom.bin after the vendor image"
                )
            }
            VerifyError::BadLoader { reason } => {
                write!(f, "ldrom.bin is not a plausible loader: {reason}")
            }
            VerifyError::LoaderMirrorsApplication => write!(
                f,
                "the loader read is a copy of the application's first {LDROM_SIZE} bytes: \
                 the probe did not reach the loader flash"
            ),
            VerifyError::BadArgs(m) => write!(f, "{m}"),
            VerifyError::Io(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for VerifyError {}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn missing(path: &Path, what: &'static str) -> VerifyError {
    VerifyError::Missing {
        path: path.display().to_string(),
        what,
    }
}

/// Read a file that must exist and must not be empty.
fn read_required(path: &Path) -> Result<Vec<u8>, VerifyError> {
    match fs::read(path) {
        Ok(b) if b.is_empty() => Err(missing(path, "empty")),
        Ok(b) => Ok(b),
        Err(e) if e.kind() == ErrorKind::NotFound => Err(missing(path, "missing")),
        Err(e) => Err(VerifyError::Io(format!(
            "cannot read {}: {e}",
            path.display()
        ))),
    }
}

/// Read a file that may be absent; if it is there it must not be empty.
fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, VerifyError> {
    match fs::read(path) {
        Ok(b) if b.is_empty() => Err(missing(path, "empty")),
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(VerifyError::Io(format!(
            "cannot read {}: {e}",
            path.display()
        ))),
    }
}

/// The offset of the first byte where two buffers differ, counting a length
/// difference as a difference at the end of the shorter one.
fn first_difference(a: &[u8], b: &[u8]) -> Option<usize> {
    if let Some(i) = a.iter().zip(b).position(|(x, y)| x != y) {
        return Some(i);
    }
    (a.len() != b.len()).then(|| a.len().min(b.len()))
}

fn is_blank(bytes: &[u8]) -> bool {
    bytes.iter().all(|&b| b == 0xff) || bytes.iter().all(|&b| b == 0x00)
}

fn check_vector_table(ldrom: &[u8]) -> Result<(), VerifyError> {
    let bad = |reason: String| Err(VerifyError::BadLoader { reason });
    let (Some(sp), Some(reset)) = (word_at(ldrom, 0), word_at(ldrom, 4)) else {
        return bad("shorter than a vector table (8 bytes)".to_string());
    };
    if !SP_RANGE.contains(&sp) {
        return bad(format!(
            "initial stack pointer {sp:#010x} is outside {:#010x}..={:#010x}",
            SP_RANGE.start(),
            SP_RANGE.end()
        ));
    }
    if reset & 1 == 0 {
        return bad(format!(
            "reset address {reset:#010x} is even (Thumb code is odd)"
        ));
    }
    Ok(())
}

/// Identity of a file on disk: device and inode, so hard links and symlinks
/// to the same file compare equal.
#[cfg(unix)]
type FileId = (u64, u64);
#[cfg(not(unix))]
type FileId = PathBuf;

#[cfg(unix)]
fn file_id(path: &Path) -> Option<FileId> {
    use std::os::unix::fs::MetadataExt;
    let m = fs::metadata(path).ok()?;
    Some((m.dev(), m.ino()))
}

#[cfg(not(unix))]
fn file_id(path: &Path) -> Option<FileId> {
    fs::canonicalize(path).ok()
}

/// Canonicalize `path` even if its tail does not exist yet: the longest
/// existing prefix is resolved (symlinks and all) and the rest is appended.
/// A `..` in the part that does not exist is refused, since it cannot be
/// resolved without creating directories.
fn resolve_lenient(path: &Path) -> Result<PathBuf, VerifyError> {
    let cwd = std::env::current_dir()
        .map_err(|e| VerifyError::Io(format!("cannot find the current directory: {e}")))?;
    let mut existing = cwd.join(path);
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut base = loop {
        match fs::canonicalize(&existing) {
            Ok(c) => break c,
            Err(_) => match (existing.file_name(), existing.parent()) {
                (Some(name), Some(parent)) => {
                    rest.push(name.to_os_string());
                    existing = parent.to_path_buf();
                }
                _ => {
                    return Err(VerifyError::BadArgs(format!(
                        "--out {} has a '..' after a part that does not exist; give a plain path",
                        path.display()
                    )))
                }
            },
        }
    };
    base.extend(rest.iter().rev());
    Ok(base)
}

/// Refuse arguments that would let one read pass as two, or that would write
/// the backup into a read: the same directory (after canonicalizing, so
/// symlinks count), the same file among the read files and the vendor image
/// (same device and inode, so hard links count), and `--out` inside a read
/// directory. Runs before any file is judged.
fn reject_aliasing(args: &VerifyArgs) -> Result<(), VerifyError> {
    let c1 = fs::canonicalize(&args.read1).ok();
    let c2 = fs::canonicalize(&args.read2).ok();
    if let (Some(a), Some(b)) = (&c1, &c2) {
        if a == b {
            return Err(VerifyError::BadArgs(format!(
                "--read1 and --read2 are the same directory ({}); two reads are needed",
                a.display()
            )));
        }
    }

    let mut candidates: Vec<(String, PathBuf)> = Vec::new();
    for (label, dir) in [("--read1", &args.read1), ("--read2", &args.read2)] {
        for name in ["aprom.bin", "ldrom.bin", "config.txt"] {
            candidates.push((format!("{label} {name}"), dir.join(name)));
        }
    }
    candidates.push(("--vendor-image".to_string(), args.vendor_image.clone()));
    let mut seen: Vec<(String, PathBuf, FileId)> = Vec::new();
    for (label, path) in candidates {
        let Some(id) = file_id(&path) else { continue };
        if let Some((other, other_path, _)) = seen.iter().find(|(_, _, i)| *i == id) {
            return Err(VerifyError::BadArgs(format!(
                "{other} ({}) and {label} ({}) are the same file; \
                 the two reads and the vendor image must be different files",
                other_path.display(),
                path.display()
            )));
        }
        seen.push((label, path, id));
    }

    let out = resolve_lenient(&args.out)?;
    for (label, dir) in [("--read1", c1), ("--read2", c2)] {
        if let Some(dir) = dir {
            if out.starts_with(&dir) {
                return Err(VerifyError::BadArgs(format!(
                    "--out {} is inside the {label} directory {}; write the backup somewhere else",
                    args.out.display(),
                    dir.display()
                )));
            }
        }
    }
    Ok(())
}

fn word_at(bytes: &[u8], at: usize) -> Option<u32> {
    let w: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(w))
}

/// Judge two reads of an M032 chip and, only if they are a real and complete
/// backup, write read 1 and `MANIFEST.json` to `args.out`.
///
/// First the arguments are refused if one read could pass as two or `--out`
/// is inside a read (exit 1). Checks then run in this order, each with its
/// own exit code: files present and
/// not empty (3); `aprom.bin` 0x20000 and `ldrom.bin` 0x1000 bytes (9); the
/// two reads identical (4); no blank file (5); `aprom.bin`
/// starts with the vendor image (6); the serial is in `aprom.bin` after the
/// vendor image (7); `ldrom.bin` starts with a plausible vector table (8) and
/// is not a copy of the first 4096 bytes of `aprom.bin` (10).
pub fn verify_m032(args: &VerifyArgs) -> Result<Manifest, VerifyError> {
    if args.serial.is_empty() || !args.serial.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(VerifyError::BadArgs(
            "the serial must be one or more printable ASCII characters, no spaces".to_string(),
        ));
    }

    // Before anything is read: one read must not pass as two.
    reject_aliasing(args)?;

    // 3: everything present and not empty, before anything is compared.
    let aprom1 = read_required(&args.read1.join("aprom.bin"))?;
    let ldrom1 = read_required(&args.read1.join("ldrom.bin"))?;
    let aprom2 = read_required(&args.read2.join("aprom.bin"))?;
    let ldrom2 = read_required(&args.read2.join("ldrom.bin"))?;
    let config1 = read_optional(&args.read1.join("config.txt"))?;
    let config2 = read_optional(&args.read2.join("config.txt"))?;
    let config = match (config1, config2) {
        (None, None) => None,
        (Some(a), Some(b)) => Some((a, b)),
        (Some(_), None) => return Err(missing(&args.read2.join("config.txt"), "missing")),
        (None, Some(_)) => return Err(missing(&args.read1.join("config.txt"), "missing")),
    };
    let vendor = read_required(&args.vendor_image)?;

    // 9: a read of the wrong size is not a backup of this chip.
    for (name, expected, bytes) in [
        ("aprom.bin", APROM_SIZE, &aprom1),
        ("aprom.bin", APROM_SIZE, &aprom2),
        ("ldrom.bin", LDROM_SIZE, &ldrom1),
        ("ldrom.bin", LDROM_SIZE, &ldrom2),
    ] {
        if bytes.len() != expected {
            return Err(VerifyError::BadSize {
                name: name.to_string(),
                found: bytes.len(),
                expected,
            });
        }
    }

    // 4: the two reads agree.
    let mut pairs: Vec<(&str, &[u8], &[u8])> = vec![
        ("aprom.bin", &aprom1, &aprom2),
        ("ldrom.bin", &ldrom1, &ldrom2),
    ];
    if let Some((a, b)) = &config {
        pairs.push(("config.txt", a, b));
    }
    for (name, a, b) in pairs {
        if let Some(offset) = first_difference(a, b) {
            return Err(VerifyError::Differ {
                name: name.to_string(),
                offset,
            });
        }
    }

    // 5: a locked chip may answer with blanks and no error.
    for (name, bytes) in [("aprom.bin", &aprom1), ("ldrom.bin", &ldrom1)] {
        if is_blank(bytes) {
            return Err(VerifyError::Blank {
                name: name.to_string(),
            });
        }
    }

    // 6: the application is the vendor's.
    let app_difference = aprom1
        .iter()
        .zip(&vendor)
        .position(|(a, v)| a != v)
        .or_else(|| (vendor.len() > aprom1.len()).then_some(aprom1.len()));
    if let Some(offset) = app_difference {
        return Err(VerifyError::WrongApplication { offset });
    }

    // 7: the serial is in the application area, after the vendor image: a
    // serial-like string inside the vendor's own image proves nothing.
    let needle = args.serial.as_bytes();
    let after_vendor = aprom1.get(vendor.len()..).unwrap_or_default();
    if !after_vendor.windows(needle.len()).any(|w| w == needle) {
        return Err(VerifyError::SerialNotFound {
            serial: args.serial.clone(),
        });
    }

    // 8: the loader looks like code.
    check_vector_table(&ldrom1)?;

    // 10: and is not the application read a second time, which is what a
    // plain read of an unmapped loader region could return.
    if aprom1.starts_with(&ldrom1) {
        return Err(VerifyError::LoaderMirrorsApplication);
    }

    let ldrom_crc32 = crc32fast::hash(&ldrom1);
    let mut files = vec![("aprom.bin", &aprom1), ("ldrom.bin", &ldrom1)];
    if let Some((a, _)) = &config {
        files.push(("config.txt", a));
    }
    let manifest = Manifest {
        tool_version: env!("CARGO_PKG_VERSION").to_string(),
        date: args.date.clone(),
        serial: args.serial.clone(),
        files: files
            .iter()
            .map(|(name, bytes)| ManifestFile {
                name: (*name).to_string(),
                size: bytes.len() as u64,
                sha256: sha256_hex(bytes),
            })
            .collect(),
        vendor_image_sha256: sha256_hex(&vendor),
        ldrom_crc32,
        loader_crc_reported: args.loader_crc,
        loader_crc_warning: args.loader_crc.is_some_and(|c| c != ldrom_crc32),
    };

    // Everything passed: only now touch `--out`.
    let manifest_text = format!(
        "{}\n",
        serde_json::to_string_pretty(&manifest.to_json())
            .map_err(|e| VerifyError::Io(format!("cannot encode the manifest: {e}")))?
    );
    let mut to_write: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (*n, b.as_slice())).collect();
    to_write.push(("MANIFEST.json", manifest_text.as_bytes()));
    write_out(&args.out, &to_write)?;
    Ok(manifest)
}

/// Write the files into `out`, which must be absent or an empty directory.
/// `MANIFEST.json` goes last, so its presence means the rest is complete. On a
/// write failure, what was written is removed again.
fn write_out(out: &Path, files: &[(&str, &[u8])]) -> Result<(), VerifyError> {
    let io = |what: &str, p: &Path, e: std::io::Error| {
        VerifyError::Io(format!("cannot {what} {}: {e}", p.display()))
    };
    if out.exists() {
        let mut entries = fs::read_dir(out).map_err(|e| io("read", out, e))?;
        if entries.next().is_some() {
            return Err(VerifyError::BadArgs(format!(
                "{} is not empty; a backup is never written over existing files",
                out.display()
            )));
        }
    } else {
        fs::create_dir_all(out).map_err(|e| io("create", out, e))?;
    }
    let mut written: Vec<PathBuf> = Vec::new();
    for (name, bytes) in files {
        let path = out.join(name);
        let result = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .and_then(|mut f| {
                written.push(path.clone());
                f.write_all(bytes)?;
                f.sync_all()
            });
        if let Err(e) = result {
            for p in &written {
                let _ = fs::remove_file(p);
            }
            return Err(io("write", &path, e));
        }
    }
    Ok(())
}
