//! T024: content-based format detection (FR-002, research R13).
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use std::io::Write;

use largsform_core::format::{detect_bytes, detect_format, Format};

fn ftyp(major: &[u8; 4], compat: &[&[u8; 4]]) -> Vec<u8> {
    let size = 16 + 4 * compat.len();
    let mut v = (size as u32).to_be_bytes().to_vec();
    v.extend_from_slice(b"ftyp");
    v.extend_from_slice(major);
    v.extend_from_slice(&[0, 0, 0, 0]);
    for c in compat {
        v.extend_from_slice(*c);
    }
    v.extend_from_slice(b"\0\0\0\x08meta");
    v
}

#[test]
fn magic_bytes_for_every_format() {
    let cases: Vec<(Vec<u8>, Format)> = vec![
        (vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10], Format::Jpeg),
        (b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec(), Format::Png),
        (b"GIF89a\x01\0\x01\0".to_vec(), Format::Gif),
        (b"GIF87a\x01\0\x01\0".to_vec(), Format::Gif),
        (b"II*\0\x08\0\0\0".to_vec(), Format::Tiff),
        (b"MM\0*\0\0\0\x08".to_vec(), Format::Tiff),
        (b"RIFF\x24\0\0\0WEBPVP8 ".to_vec(), Format::Webp),
        (b"%PDF-1.7\n".to_vec(), Format::Pdf),
        (ftyp(b"heic", &[b"mif1", b"heic"]), Format::Heic),
        (ftyp(b"mif1", &[b"heic"]), Format::Heic),
        (ftyp(b"heix", &[b"mif1"]), Format::Heic),
        (ftyp(b"avif", &[b"mif1", b"miaf"]), Format::Avif),
        (ftyp(b"mif1", &[b"avif"]), Format::Avif),
        (
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec(),
            Format::Svg,
        ),
    ];
    for (bytes, want) in cases {
        assert_eq!(
            detect_bytes(&bytes),
            Some(want),
            "{:?}",
            String::from_utf8_lossy(&bytes)
        );
    }
}

#[test]
fn svg_variants() {
    let ok: &[&[u8]] = &[
        b"\xEF\xBB\xBF<svg width=\"1\"/>",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg>",
        b"<!-- made by hand -->\n\n  <svg\n viewBox=\"0 0 1 1\">",
        b"<?xml version=\"1.0\"?><!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"x.dtd\"><svg>",
    ];
    for b in ok {
        assert_eq!(
            detect_bytes(b),
            Some(Format::Svg),
            "{}",
            String::from_utf8_lossy(b)
        );
    }
    let not_svg: &[&[u8]] = &[
        b"<html><svg></svg></html>",
        b"<svgx>",
        b"<?xml version=\"1.0\"?><root/>",
    ];
    for b in not_svg {
        assert_eq!(detect_bytes(b), None, "{}", String::from_utf8_lossy(b));
    }
}

#[test]
fn unsupported_inputs() {
    for b in [
        &b""[..],
        b"\xFF\xD8",
        b"abc",
        b"RIFF\0\0\0\0WAVE",
        &[0u8; 64][..],
    ] {
        assert_eq!(detect_bytes(b), None);
    }
    let mut rng = 0x1234_5678u32;
    let random: Vec<u8> = (0..4096)
        .map(|_| {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            (rng & 0xFF) as u8
        })
        .collect();
    assert_eq!(detect_bytes(&random), None);
}

#[test]
fn extension_is_ignored() {
    let dir = tempfile::tempdir().expect("tempdir");
    let png_named_jpg = dir.path().join("png-named.jpg");
    std::fs::File::create(&png_named_jpg)
        .and_then(|mut f| f.write_all(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"))
        .expect("write");
    assert_eq!(detect_format(&png_named_jpg).expect("detect"), Format::Png);

    let empty = dir.path().join("empty.png");
    std::fs::write(&empty, b"").expect("write");
    let err = detect_format(&empty).expect_err("empty file");
    assert_eq!(err.kind, largsform_core::error::ErrorKind::Unsupported);
    assert!(err.message.contains("empty.png"));

    let missing = dir.path().join("missing.png");
    assert_eq!(
        detect_format(&missing).expect_err("missing").kind,
        largsform_core::error::ErrorKind::SourceMissing
    );
}
