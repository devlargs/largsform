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

// ---------------------------------------------------------------------------------------------
// T042: end-to-end metadata checks
// ---------------------------------------------------------------------------------------------

mod common;

use common::{convert, sample};
use largsform_core::format::Format;
use largsform_core::metadata::{read_exif, read_icc};

/// Finds an ASCII tag value or GPS IFD presence in a TIFF blob by byte search (good enough for
/// the synthetic fixtures, whose strings are unique).
fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

fn has_gps_ifd(tiff: &[u8]) -> bool {
    // GPSInfo pointer tag 0x8825, little-endian.
    contains(tiff, &[0x25, 0x88, 0x04, 0x00])
}

#[test]
fn gps_jpg_keeps_camera_date_and_gps() {
    for target in [Format::Png, Format::Webp, Format::Avif] {
        let dir = tempfile::tempdir().expect("tempdir");
        let out = convert(&sample("gps.jpg"), target, dir.path()).expect("convert");
        let bytes = std::fs::read(&out[0].path).expect("read");
        let exif = match target {
            Format::Avif => heifer::read_metadata(&bytes)
                .expect("meta")
                .exif
                .expect("avif exif"),
            _ => read_exif(&bytes, target).expect("exif present"),
        };
        let exif = exif
            [largsform_core::metadata::tiff_header_offset(&exif).expect("tiff header")..]
            .to_vec();
        assert!(contains(&exif, b"Largsform Test Camera"), "{target:?} Make");
        assert!(contains(&exif, b"LTC-1"), "{target:?} Model");
        assert!(
            contains(&exif, b"2026:06:01 09:30:00"),
            "{target:?} DateTimeOriginal"
        );
        assert!(has_gps_ifd(&exif), "{target:?} GPS");
        assert_eq!(read_orientation(&exif), Some(1), "{target:?} orientation");
    }
}

#[test]
fn rotated_jpg_is_rotated_and_tag_reset() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = convert(&sample("rotated-6.jpg"), Format::Png, dir.path()).expect("convert");
    let img = image::open(&out[0].path).expect("decode");
    assert_eq!((img.width(), img.height()), (800, 600));
    // The red marker must end up top-left after rotation.
    let p = img.to_rgb8().get_pixel(10, 10).0;
    assert!(p[0] > 180 && p[1] < 80 && p[2] < 80, "{p:?}");
    let bytes = std::fs::read(&out[0].path).expect("read");
    let exif = read_exif(&bytes, Format::Png).expect("exif");
    assert_eq!(read_orientation(&exif), Some(1));
}

#[test]
fn heic_p3_to_png_keeps_icc() {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = std::fs::read(sample("iphone-10bit-p3.heic")).expect("read");
    let icc = heifer::read_metadata(&src)
        .expect("meta")
        .icc_profile
        .expect("source icc");
    let out = convert(&sample("iphone-10bit-p3.heic"), Format::Png, dir.path()).expect("convert");
    let bytes = std::fs::read(&out[0].path).expect("read");
    assert_eq!(
        read_icc(&bytes, Format::Png).as_deref(),
        Some(icc.as_slice())
    );
    // 10-bit source keeps 16 bits per channel in PNG.
    let img = image::open(&out[0].path).expect("decode");
    assert_eq!(img.color(), image::ColorType::Rgb16);
}

#[test]
fn alpha_png_to_jpg_is_white_where_transparent() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = convert(&sample("alpha.png"), Format::Jpeg, dir.path()).expect("convert");
    let img = image::open(&out[0].path).expect("decode").to_rgb8();
    let p = img.get_pixel(1, 1).0;
    assert!(
        p.iter().all(|&c| c > 245),
        "corner should be white, got {p:?}"
    );
}
