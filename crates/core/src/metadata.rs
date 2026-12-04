//! Metadata preservation (FR-015, research R11).
//!
//! Source EXIF, ICC and XMP are carried through conversion and written into outputs that can
//! hold them (JPG, PNG, WebP, AVIF). After the pixels are rotated upright, the EXIF orientation
//! tag is reset to 1 so viewers do not rotate the image a second time.

use img_parts::jpeg::{markers, Jpeg, JpegSegment};
use img_parts::png::{Png, PngChunk};
use img_parts::riff::{RiffChunk, RiffContent};
use img_parts::webp::WebP;
use img_parts::{Bytes, ImageEXIF, ImageICC};

use crate::format::Format;

/// Metadata carried from a source image to its outputs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MetadataBundle {
    /// Raw EXIF as a TIFF structure (starting with `II*\0` or `MM\0*`), without any
    /// `Exif\0\0` prefix.
    pub exif: Option<Vec<u8>>,
    pub icc: Option<Vec<u8>>,
    pub xmp: Option<Vec<u8>>,
}

impl MetadataBundle {
    pub fn is_empty(&self) -> bool {
        self.exif.is_none() && self.icc.is_none() && self.xmp.is_none()
    }

    /// Normalizes and stores an EXIF blob from any container (`Exif\0\0` prefix, HEIF 4-byte
    /// offset header, or bare TIFF). Invalid blobs are dropped.
    pub fn set_exif_from_container(&mut self, raw: &[u8]) {
        self.exif = tiff_header_offset(raw).map(|off| raw[off..].to_vec());
    }
}

/// Errors from the EXIF patcher. Never a panic (Constitution I).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MetadataError {
    #[error("EXIF data is malformed: {0}")]
    Malformed(&'static str),
    #[error("could not write metadata: {0}")]
    Write(String),
}

/// Finds the start of the TIFF header inside an EXIF blob.
pub fn tiff_header_offset(raw: &[u8]) -> Option<usize> {
    let is_tiff = |b: &[u8]| b.starts_with(b"II*\0") || b.starts_with(b"MM\0*");
    if is_tiff(raw) {
        return Some(0);
    }
    if raw.starts_with(b"Exif\0\0") && is_tiff(&raw[6..]) {
        return Some(6);
    }
    // HEIF Exif items: 4-byte big-endian offset to the TIFF header, then the data.
    if raw.len() >= 4 {
        let off = u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]) as usize;
        let start = 4usize.checked_add(off)?;
        if raw.get(start..).is_some_and(is_tiff) {
            return Some(start);
        }
    }
    None
}

/// Resets the EXIF orientation tag (0x0112) in IFD0 to 1, editing the TIFF blob in place.
/// Returns `Ok(false)` when the tag is absent. Never touches other tags.
pub fn reset_orientation(exif: &mut [u8]) -> Result<bool, MetadataError> {
    const ORIENTATION: u16 = 0x0112;
    const SHORT: u16 = 3;

    let le = match exif.get(0..4) {
        Some(b"II*\0") => true,
        Some(b"MM\0*") => false,
        _ => return Err(MetadataError::Malformed("missing TIFF header")),
    };
    let rd16 = |b: &[u8], at: usize| -> Option<u16> {
        let s = b.get(at..at + 2)?;
        Some(if le {
            u16::from_le_bytes([s[0], s[1]])
        } else {
            u16::from_be_bytes([s[0], s[1]])
        })
    };
    let rd32 = |b: &[u8], at: usize| -> Option<u32> {
        let s = b.get(at..at + 4)?;
        let a = [s[0], s[1], s[2], s[3]];
        Some(if le {
            u32::from_le_bytes(a)
        } else {
            u32::from_be_bytes(a)
        })
    };

    let ifd0 = rd32(exif, 4).ok_or(MetadataError::Malformed("truncated header"))? as usize;
    let count = rd16(exif, ifd0).ok_or(MetadataError::Malformed("IFD0 out of range"))? as usize;
    for i in 0..count {
        let entry = ifd0
            .checked_add(2 + i * 12)
            .ok_or(MetadataError::Malformed("IFD0 overflow"))?;
        let tag = rd16(exif, entry).ok_or(MetadataError::Malformed("IFD0 entry out of range"))?;
        if tag != ORIENTATION {
            continue;
        }
        let ty = rd16(exif, entry + 2).ok_or(MetadataError::Malformed("bad entry"))?;
        if ty != SHORT {
            return Err(MetadataError::Malformed("orientation is not a SHORT"));
        }
        // A single SHORT value is stored in the first 2 bytes of the 4-byte value field.
        let slot = exif
            .get_mut(entry + 8..entry + 10)
            .ok_or(MetadataError::Malformed("orientation value out of range"))?;
        let one = if le {
            1u16.to_le_bytes()
        } else {
            1u16.to_be_bytes()
        };
        slot.copy_from_slice(&one);
        return Ok(true);
    }
    Ok(false)
}

const XMP_JPEG_PREFIX: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

/// Writes `bundle` into an encoded JPG, PNG or WebP file. Other formats are returned unchanged
/// (AVIF metadata is written by its encoder; ICO, SVG and PDF cannot carry it).
pub fn write_metadata(
    encoded: Vec<u8>,
    format: Format,
    bundle: &MetadataBundle,
) -> Result<Vec<u8>, MetadataError> {
    if bundle.is_empty() {
        return Ok(encoded);
    }
    let w = |e: img_parts::Error| MetadataError::Write(e.to_string());
    let bytes = Bytes::from(encoded);
    let exif = bundle.exif.clone().map(Bytes::from);
    let icc = bundle.icc.clone().map(Bytes::from);

    match format {
        Format::Jpeg => {
            let mut jpeg = Jpeg::from_bytes(bytes).map_err(w)?;
            if let Some(xmp) = &bundle.xmp {
                let mut contents = XMP_JPEG_PREFIX.to_vec();
                contents.extend_from_slice(xmp);
                if contents.len() <= 65533 {
                    // After SOI-adjacent APP0/APP1 segments, before the frame header.
                    let pos = jpeg
                        .segments()
                        .iter()
                        .position(|s| !matches!(s.marker(), markers::APP0 | markers::APP1))
                        .unwrap_or(0);
                    jpeg.segments_mut().insert(
                        pos,
                        JpegSegment::new_with_contents(markers::APP1, Bytes::from(contents)),
                    );
                }
            }
            jpeg.set_icc_profile(icc);
            jpeg.set_exif(exif);
            Ok(jpeg.encoder().bytes().to_vec())
        }
        Format::Png => {
            let mut png = Png::from_bytes(bytes).map_err(w)?;
            png.set_icc_profile(icc);
            png.set_exif(exif);
            if let Some(xmp) = &bundle.xmp {
                // iTXt: keyword\0 compression-flag compression-method language\0 translated\0 text
                let mut c = b"XML:com.adobe.xmp\0\0\0\0\0".to_vec();
                c.extend_from_slice(xmp);
                let chunks = png.chunks_mut();
                let iend = chunks
                    .iter()
                    .position(|ch| &ch.kind() == b"IEND")
                    .unwrap_or(chunks.len());
                chunks.insert(iend, PngChunk::new(*b"iTXt", Bytes::from(c)));
            }
            Ok(png.encoder().bytes().to_vec())
        }
        Format::Webp => {
            let mut webp = WebP::from_bytes(bytes).map_err(w)?;
            if let Some(xmp) = &bundle.xmp {
                webp.chunks_mut().push(RiffChunk::new(
                    *b"XMP ",
                    RiffContent::Data(Bytes::from(xmp.clone())),
                ));
            }
            webp.set_icc_profile(icc);
            // set_exif also recomputes the VP8X feature flags (ICC, EXIF, XMP).
            webp.set_exif(exif);
            Ok(webp.encoder().bytes().to_vec())
        }
        _ => Ok(bytes.to_vec()),
    }
}

/// Reads back EXIF from an encoded JPG, PNG or WebP (used by tests and diagnostics).
pub fn read_exif(encoded: &[u8], format: Format) -> Option<Vec<u8>> {
    let bytes = Bytes::copy_from_slice(encoded);
    let exif = match format {
        Format::Jpeg => Jpeg::from_bytes(bytes).ok()?.exif(),
        Format::Png => Png::from_bytes(bytes).ok()?.exif(),
        Format::Webp => WebP::from_bytes(bytes).ok()?.exif(),
        _ => None,
    }?;
    Some(exif.to_vec())
}

/// Reads back the ICC profile from an encoded JPG, PNG or WebP.
pub fn read_icc(encoded: &[u8], format: Format) -> Option<Vec<u8>> {
    let bytes = Bytes::copy_from_slice(encoded);
    let icc = match format {
        Format::Jpeg => Jpeg::from_bytes(bytes).ok()?.icc_profile(),
        Format::Png => Png::from_bytes(bytes).ok()?.icc_profile(),
        Format::Webp => WebP::from_bytes(bytes).ok()?.icc_profile(),
        _ => None,
    }?;
    Some(icc.to_vec())
}

/// Reads the orientation value (1–8) from a TIFF-structured EXIF blob.
pub fn read_orientation(exif: &[u8]) -> Option<u16> {
    let le = match exif.get(0..4)? {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return None,
    };
    let rd16 = |at: usize| -> Option<u16> {
        let s = exif.get(at..at + 2)?;
        Some(if le {
            u16::from_le_bytes([s[0], s[1]])
        } else {
            u16::from_be_bytes([s[0], s[1]])
        })
    };
    let s = exif.get(4..8)?;
    let ifd0 = if le {
        u32::from_le_bytes([s[0], s[1], s[2], s[3]])
    } else {
        u32::from_be_bytes([s[0], s[1], s[2], s[3]])
    } as usize;
    let count = rd16(ifd0)? as usize;
    (0..count).find_map(|i| {
        let e = ifd0 + 2 + i * 12;
        (rd16(e)? == 0x0112).then(|| rd16(e + 8)).flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal EXIF with IFD0 = [Make "AB", Orientation = `o`].
    pub(crate) fn sample_exif(le: bool, o: u16) -> Vec<u8> {
        let p16 = |v: u16| if le { v.to_le_bytes() } else { v.to_be_bytes() };
        let p32 = |v: u32| if le { v.to_le_bytes() } else { v.to_be_bytes() };
        let mut v = Vec::new();
        v.extend_from_slice(if le { b"II*\0" } else { b"MM\0*" });
        v.extend_from_slice(&p32(8));
        v.extend_from_slice(&p16(2));
        // Make (0x010F), ASCII, count 3, inline "AB\0"
        v.extend_from_slice(&p16(0x010F));
        v.extend_from_slice(&p16(2));
        v.extend_from_slice(&p32(3));
        v.extend_from_slice(b"AB\0\0");
        // Orientation (0x0112), SHORT, count 1
        v.extend_from_slice(&p16(0x0112));
        v.extend_from_slice(&p16(3));
        v.extend_from_slice(&p32(1));
        v.extend_from_slice(&p16(o));
        v.extend_from_slice(&[0, 0]);
        v.extend_from_slice(&p32(0));
        v
    }

    #[test]
    fn resets_orientation_both_endians() {
        for le in [true, false] {
            for o in 1..=8 {
                let mut e = sample_exif(le, o);
                let before = e.clone();
                assert_eq!(reset_orientation(&mut e), Ok(true));
                assert_eq!(read_orientation(&e), Some(1));
                // Only the orientation value bytes changed.
                let diff: Vec<usize> = (0..e.len()).filter(|&i| e[i] != before[i]).collect();
                assert!(diff.iter().all(|&i| (30..32).contains(&i)), "{diff:?}");
            }
        }
    }

    #[test]
    fn malformed_exif_never_panics() {
        for len in 0..40 {
            let mut e = sample_exif(true, 6);
            e.truncate(len);
            let _ = reset_orientation(&mut e);
        }
        let mut garbage = vec![0xAB; 64];
        assert!(reset_orientation(&mut garbage).is_err());
        let mut bad_offset = b"II*\0\xFF\xFF\xFF\xFF".to_vec();
        assert!(reset_orientation(&mut bad_offset).is_err());
    }

    #[test]
    fn container_prefixes() {
        let tiff = sample_exif(true, 1);
        let mut exif_prefixed = b"Exif\0\0".to_vec();
        exif_prefixed.extend_from_slice(&tiff);
        let mut heif = 0u32.to_be_bytes().to_vec();
        heif.extend_from_slice(&tiff);
        for raw in [&tiff, &exif_prefixed, &heif] {
            let mut b = MetadataBundle::default();
            b.set_exif_from_container(raw);
            assert_eq!(b.exif.as_deref(), Some(tiff.as_slice()));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests_support {
    /// Little-endian EXIF with a Make tag and the given orientation.
    pub fn exif_with_orientation(o: u16) -> Vec<u8> {
        super::tests::sample_exif(true, o)
    }
}
