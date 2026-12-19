//! Split Cooler Master's firmware update file into its application image.
//!
//! `[vendor-behaviour]` The update file for the Base, the Fader and the Knob
//! is a 36-byte header followed by the application image:
//!
//! | Bytes | Content |
//! | --- | --- |
//! | 0 to 27 | identity, ASCII, space padded |
//! | 28 to 31 | image length, u32 little-endian |
//! | 32 to 35 | CRC32 (the zlib one) of the image, u32 little-endian |
//! | 36 on | the image, `length` bytes |
//!
//! The checks run in a fixed order and every one must pass before the image
//! is handed back: the file is at least 37 bytes; the identity is printable
//! ASCII; `36 + length` is the file's size exactly; the image's CRC32 equals
//! the header's.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

/// Size of the header in front of the image.
pub const HEADER_LEN: usize = 36;
/// Size of the identity field at the start of the header.
const IDENTITY_LEN: usize = 28;

/// An update file that passed every check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateFile<'a> {
    /// The identity, with the space padding trimmed.
    pub identity: &'a str,
    /// The application image: the bytes after the header.
    pub image: &'a [u8],
    /// The CRC32 of the image (equal to the header's).
    pub crc32: u32,
}

/// Why an update file was refused. Every kind exits 11.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateFileError {
    /// Shorter than the header and one byte of image.
    TooShort { len: usize },
    /// The identity holds a byte that is not printable ASCII.
    IdentityNotAscii { offset: usize, byte: u8 },
    /// `36 + length` is not the size of the file.
    LengthMismatch { length: u32, file_len: usize },
    /// The image's CRC32 is not the one in the header.
    CrcMismatch { header: u32, image: u32 },
}

impl UpdateFileError {
    /// The process exit code for this failure.
    pub fn exit_code(&self) -> i32 {
        11
    }
}

impl fmt::Display for UpdateFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UpdateFileError::TooShort { len } => write!(
                f,
                "not an update file: it is {len} bytes, and must be at least 37 \
                 (a {HEADER_LEN}-byte header and the image)"
            ),
            UpdateFileError::IdentityNotAscii { offset, byte } => write!(
                f,
                "not an update file: the identity (bytes 0 to 27) is not printable ASCII \
                 (byte {offset} is {byte:#04x})"
            ),
            UpdateFileError::LengthMismatch { length, file_len } => write!(
                f,
                "not an update file: the header's image length is {length} bytes, so the file \
                 should be {} bytes, but it is {file_len}",
                HEADER_LEN as u64 + u64::from(*length)
            ),
            UpdateFileError::CrcMismatch { header, image } => write!(
                f,
                "not an update file: the image's CRC32 is {image:08x}, \
                 but the header says {header:08x}"
            ),
        }
    }
}

impl std::error::Error for UpdateFileError {}

fn u32_le(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// Check an update file and return its identity, image and CRC32.
pub fn split_update_file(bytes: &[u8]) -> Result<UpdateFile<'_>, UpdateFileError> {
    if bytes.len() < HEADER_LEN + 1 {
        return Err(UpdateFileError::TooShort { len: bytes.len() });
    }

    let identity = &bytes[..IDENTITY_LEN];
    if let Some(offset) = identity.iter().position(|b| !(0x20..=0x7e).contains(b)) {
        return Err(UpdateFileError::IdentityNotAscii {
            offset,
            byte: identity[offset],
        });
    }

    let length = u32_le(bytes, IDENTITY_LEN);
    if HEADER_LEN as u64 + u64::from(length) != bytes.len() as u64 {
        return Err(UpdateFileError::LengthMismatch {
            length,
            file_len: bytes.len(),
        });
    }

    let header = u32_le(bytes, IDENTITY_LEN + 4);
    let image = &bytes[HEADER_LEN..];
    let crc32 = crc32fast::hash(image);
    if crc32 != header {
        return Err(UpdateFileError::CrcMismatch {
            header,
            image: crc32,
        });
    }

    let identity = std::str::from_utf8(identity)
        .expect("printable ASCII is UTF-8")
        .trim();
    Ok(UpdateFile {
        identity,
        image,
        crc32,
    })
}

/// Write `bytes` to a new file at `path`. An existing file is never
/// overwritten (the error is `AlreadyExists`); if the write fails partway,
/// the new file is removed again.
pub fn write_new_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    if result.is_err() {
        drop(file);
        let _ = fs::remove_file(path);
    }
    result
}
