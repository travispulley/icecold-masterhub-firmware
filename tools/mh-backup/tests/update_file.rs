//! Splitting the vendor's update file into its header and application image.
//! Every file here is built in the test; none is a real vendor file.
use mh_backup::{split_update_file, UpdateFile, UpdateFileError};

const IDENTITY: &str = "Example Unit E000";

fn image() -> Vec<u8> {
    (0..3000u32).map(|i| (i * 13 + 5) as u8).collect()
}

/// A 36-byte header (identity space padded to 28 bytes, then the length and
/// the CRC32, little-endian) followed by the image.
fn build(identity: &[u8], length: u32, crc: u32, image: &[u8]) -> Vec<u8> {
    let mut f = vec![b' '; 28];
    f[..identity.len()].copy_from_slice(identity);
    f.extend_from_slice(&length.to_le_bytes());
    f.extend_from_slice(&crc.to_le_bytes());
    f.extend_from_slice(image);
    f
}

fn good(image: &[u8]) -> Vec<u8> {
    build(
        IDENTITY.as_bytes(),
        image.len() as u32,
        crc32fast::hash(image),
        image,
    )
}

fn expect_err(bytes: &[u8]) -> UpdateFileError {
    let e = split_update_file(bytes).expect_err("the file should have been refused");
    assert_eq!(e.exit_code(), 11, "{e}");
    e
}

#[test]
fn a_good_file_gives_the_image_and_the_trimmed_identity() {
    let img = image();
    let file = good(&img);
    let got = split_update_file(&file).unwrap();
    assert_eq!(
        got,
        UpdateFile {
            identity: IDENTITY,
            image: &img,
            crc32: crc32fast::hash(&img),
        }
    );
}

#[test]
fn the_crc_is_the_zlib_one_read_little_endian() {
    // The standard check value of CRC-32 (the one zlib computes).
    let file = build(b"X", 9, 0xcbf4_3926, b"123456789");
    assert_eq!(&file[32..36], &[0x26, 0x39, 0xf4, 0xcb]);
    let got = split_update_file(&file).unwrap();
    assert_eq!(got.crc32, 0xcbf4_3926);
    assert_eq!(got.image, b"123456789");
    assert_eq!(got.identity, "X");
}

#[test]
fn a_one_byte_image_is_the_shortest_file_accepted() {
    let file = good(&[0x42]);
    assert_eq!(file.len(), 37);
    assert_eq!(split_update_file(&file).unwrap().image, &[0x42]);
}

#[test]
fn too_short_is_refused() {
    for len in [0, 1, 35, 36] {
        let file = build(IDENTITY.as_bytes(), 0, 0, &[]);
        let e = expect_err(&file[..len]);
        assert!(
            matches!(e, UpdateFileError::TooShort { len: l } if l == len),
            "{len}: {e:?}"
        );
        assert!(e.to_string().contains("at least 37"), "{e}");
    }
}

#[test]
fn an_identity_that_is_not_printable_ascii_is_refused() {
    let img = image();
    for (at, byte) in [
        (0usize, 0x80u8),
        (5, 0x00),
        (27, 0x7f),
        (10, b'\n'),
        (3, 0xe9),
    ] {
        let mut file = good(&img);
        file[at] = byte;
        let e = expect_err(&file);
        assert!(
            matches!(e, UpdateFileError::IdentityNotAscii { offset, byte: b } if offset == at && b == byte),
            "{at}: {e:?}"
        );
        assert!(e.to_string().contains("identity"), "{e}");
    }
}

#[test]
fn a_length_longer_than_the_file_is_refused() {
    let img = image();
    let file = build(
        IDENTITY.as_bytes(),
        img.len() as u32 + 1,
        crc32fast::hash(&img),
        &img,
    );
    let e = expect_err(&file);
    assert_eq!(
        e,
        UpdateFileError::LengthMismatch {
            length: img.len() as u32 + 1,
            file_len: file.len(),
        }
    );
    assert!(e.to_string().contains("length"), "{e}");
}

#[test]
fn a_length_shorter_than_the_file_is_refused() {
    // Trailing bytes after the image: the header's length is not the whole rest.
    let img = image();
    let mut file = good(&img);
    file.extend_from_slice(b"trailing");
    let e = expect_err(&file);
    assert_eq!(
        e,
        UpdateFileError::LengthMismatch {
            length: img.len() as u32,
            file_len: file.len(),
        }
    );
}

#[test]
fn the_largest_length_is_a_mismatch_not_an_overflow() {
    let file = build(IDENTITY.as_bytes(), u32::MAX, 0, &image());
    assert!(matches!(
        expect_err(&file),
        UpdateFileError::LengthMismatch {
            length: u32::MAX,
            ..
        }
    ));
}

#[test]
fn a_wrong_crc_is_refused() {
    let img = image();
    let right = crc32fast::hash(&img);
    let file = build(IDENTITY.as_bytes(), img.len() as u32, right ^ 1, &img);
    let e = expect_err(&file);
    assert_eq!(
        e,
        UpdateFileError::CrcMismatch {
            header: right ^ 1,
            image: right,
        }
    );
    assert!(e.to_string().contains("CRC32"), "{e}");

    // A changed image byte under a right header is the same failure.
    let mut file = good(&img);
    file[100] ^= 0x10;
    assert!(matches!(
        expect_err(&file),
        UpdateFileError::CrcMismatch { .. }
    ));
}

#[test]
fn the_checks_run_in_order() {
    // Bad identity, bad length and bad CRC at once: the identity is reported.
    let img = image();
    let mut file = build(IDENTITY.as_bytes(), 7, 0, &img);
    file[0] = 0xff;
    assert!(matches!(
        expect_err(&file),
        UpdateFileError::IdentityNotAscii { .. }
    ));
    // Bad length and bad CRC: the length is reported.
    let file = build(IDENTITY.as_bytes(), 7, 0, &img);
    assert!(matches!(
        expect_err(&file),
        UpdateFileError::LengthMismatch { .. }
    ));
}
