//! T026: EXIF orientation patcher. End-to-end metadata checks are added with the encoders (T042).
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use largsform_core::metadata::{read_orientation, reset_orientation, MetadataBundle};

/// EXIF with IFD0 = [Make, Model, Orientation, ExifIFD pointer] and an Exif IFD with one tag.
fn exif(le: bool, orientation: u16) -> Vec<u8> {
    let p16 = |v: u16| if le { v.to_le_bytes() } else { v.to_be_bytes() };
    let p32 = |v: u32| if le { v.to_le_bytes() } else { v.to_be_bytes() };
    let mut v = Vec::new();
    v.extend_from_slice(if le { b"II*\0" } else { b"MM\0*" });
    v.extend_from_slice(&p32(8));
    v.extend_from_slice(&p16(4));
    let entry = |v: &mut Vec<u8>, tag: u16, ty: u16, count: u32, value: [u8; 4]| {
        v.extend_from_slice(&p16(tag));
        v.extend_from_slice(&p16(ty));
        v.extend_from_slice(&p32(count));
        v.extend_from_slice(&value);
    };
    entry(&mut v, 0x010F, 2, 4, *b"Cam\0");
    entry(&mut v, 0x0110, 2, 4, *b"X10\0");
    let o = p16(orientation);
    entry(&mut v, 0x0112, 3, 1, [o[0], o[1], 0, 0]);
    let exif_ifd = 8 + 2 + 4 * 12 + 4;
    entry(&mut v, 0x8769, 4, 1, p32(exif_ifd as u32));
    v.extend_from_slice(&p32(0));
    v.extend_from_slice(&p16(1));
    entry(&mut v, 0x9003, 2, 4, *b"2026");
    v.extend_from_slice(&p32(0));
    v
}

#[test]
fn every_orientation_reset_in_both_byte_orders() {
    for le in [true, false] {
        for o in 1..=8u16 {
            let mut e = exif(le, o);
            let before = e.clone();
            assert_eq!(read_orientation(&e), Some(o));
            assert_eq!(reset_orientation(&mut e), Ok(true));
            assert_eq!(read_orientation(&e), Some(1));
            let changed: Vec<usize> = (0..e.len()).filter(|&i| e[i] != before[i]).collect();
            // Orientation is the 3rd IFD0 entry: value bytes at 10 + 2*12 + 8.
            assert!(changed.iter().all(|&i| i == 42 || i == 43), "{changed:?}");
        }
    }
}

#[test]
fn absent_tag_returns_false() {
    let mut e = exif(true, 6);
    e[10 + 24] = 0x13; // rename the orientation tag to 0x0113
    assert_eq!(reset_orientation(&mut e), Ok(false));
}

#[test]
fn truncated_and_garbage_never_panic() {
    let full = exif(false, 8);
    for len in 0..full.len() {
        let mut e = full[..len].to_vec();
        let _ = reset_orientation(&mut e);
        let _ = read_orientation(&e);
    }
    let mut g = vec![0x5A; 128];
    assert!(reset_orientation(&mut g).is_err());
    // Huge IFD count pointing past the end.
    let mut huge = b"II*\0\x08\0\0\0\xFF\xFF".to_vec();
    let _ = reset_orientation(&mut huge);
}

#[test]
fn bundle_normalizes_container_prefixes() {
    let tiff = exif(true, 3);
    let mut prefixed = b"Exif\0\0".to_vec();
    prefixed.extend_from_slice(&tiff);
    let mut b = MetadataBundle::default();
    b.set_exif_from_container(&prefixed);
    assert_eq!(b.exif.as_deref(), Some(tiff.as_slice()));
    b.set_exif_from_container(b"not exif at all");
    assert!(b.exif.is_none());
}
