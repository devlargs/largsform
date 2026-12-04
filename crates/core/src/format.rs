//! Supported formats, content-based detection (FR-002, research R13), and header-only
//! inspection for the file list.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{ConversionError, ErrorKind, Result};

/// Every format Largsform knows about. Serialized as the lowercase names used over IPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Format {
    #[serde(rename = "jpg")]
    Jpeg,
    #[serde(rename = "png")]
    Png,
    #[serde(rename = "webp")]
    Webp,
    #[serde(rename = "avif")]
    Avif,
    #[serde(rename = "heic")]
    Heic,
    #[serde(rename = "tiff")]
    Tiff,
    #[serde(rename = "gif")]
    Gif,
    #[serde(rename = "svg")]
    Svg,
    #[serde(rename = "pdf")]
    Pdf,
    #[serde(rename = "ico")]
    Ico,
}

impl Format {
    pub const ALL: [Format; 10] = [
        Format::Jpeg,
        Format::Png,
        Format::Webp,
        Format::Avif,
        Format::Heic,
        Format::Tiff,
        Format::Gif,
        Format::Svg,
        Format::Pdf,
        Format::Ico,
    ];

    /// Formats the app can read (9).
    pub fn is_input(self) -> bool {
        !matches!(self, Format::Ico)
    }

    /// Formats the app can write (7).
    pub fn is_output(self) -> bool {
        !matches!(self, Format::Heic | Format::Tiff | Format::Gif)
    }

    /// File extension used for output names.
    pub fn extension(self) -> &'static str {
        match self {
            Format::Jpeg => "jpg",
            Format::Png => "png",
            Format::Webp => "webp",
            Format::Avif => "avif",
            Format::Heic => "heic",
            Format::Tiff => "tiff",
            Format::Gif => "gif",
            Format::Svg => "svg",
            Format::Pdf => "pdf",
            Format::Ico => "ico",
        }
    }

    /// Human-readable name, e.g. for UI labels.
    pub fn label(self) -> &'static str {
        match self {
            Format::Jpeg => "JPG",
            Format::Png => "PNG",
            Format::Webp => "WebP",
            Format::Avif => "AVIF",
            Format::Heic => "HEIC",
            Format::Tiff => "TIFF",
            Format::Gif => "GIF",
            Format::Svg => "SVG",
            Format::Pdf => "PDF",
            Format::Ico => "ICO",
        }
    }

    /// Output uses a lossy quality setting (FR-008).
    pub fn is_lossy_output(self) -> bool {
        matches!(self, Format::Jpeg | Format::Webp | Format::Avif)
    }

    /// The format can store transparency.
    pub fn supports_alpha(self) -> bool {
        !matches!(self, Format::Jpeg)
    }

    /// The format can store EXIF metadata (FR-015).
    pub fn carries_exif(self) -> bool {
        matches!(
            self,
            Format::Jpeg | Format::Png | Format::Webp | Format::Avif | Format::Heic | Format::Tiff
        )
    }

    /// The output path embeds an ICC color profile (research R12). AVIF output is converted to
    /// sRGB instead, because the AVIF encoder (`ravif`) cannot embed ICC profiles.
    pub fn carries_icc(self) -> bool {
        matches!(
            self,
            Format::Jpeg | Format::Png | Format::Webp | Format::Heic | Format::Tiff
        )
    }

    /// The `image` crate format for formats it decodes or encodes.
    pub fn image_format(self) -> Option<image::ImageFormat> {
        Some(match self {
            Format::Jpeg => image::ImageFormat::Jpeg,
            Format::Png => image::ImageFormat::Png,
            Format::Webp => image::ImageFormat::WebP,
            Format::Tiff => image::ImageFormat::Tiff,
            Format::Gif => image::ImageFormat::Gif,
            Format::Ico => image::ImageFormat::Ico,
            Format::Avif => image::ImageFormat::Avif,
            Format::Heic | Format::Svg | Format::Pdf => return None,
        })
    }
}

/// Maximum number of bytes read for detection.
pub const SNIFF_LEN: usize = 4096;

/// Detects a file's format from its contents (never its extension). FR-002.
pub fn detect_format(path: &Path) -> Result<Format> {
    let mut file = File::open(path).map_err(|e| ConversionError::from_read_io(&e, path))?;
    let mut buf = Vec::with_capacity(SNIFF_LEN);
    file.by_ref()
        .take(SNIFF_LEN as u64)
        .read_to_end(&mut buf)
        .map_err(|e| ConversionError::from_read_io(&e, path))?;
    detect_bytes(&buf).ok_or_else(|| ConversionError::for_path(ErrorKind::Unsupported, path))
}

/// Detects a format from the first bytes of a file.
pub fn detect_bytes(b: &[u8]) -> Option<Format> {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(Format::Jpeg);
    }
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(Format::Png);
    }
    if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        return Some(Format::Gif);
    }
    if b.starts_with(b"II*\0") || b.starts_with(b"MM\0*") {
        return Some(Format::Tiff);
    }
    if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        return Some(Format::Webp);
    }
    if b.starts_with(b"%PDF-") {
        return Some(Format::Pdf);
    }
    if let Some(f) = detect_isobmff(b) {
        return Some(f);
    }
    if looks_like_svg(b) {
        return Some(Format::Svg);
    }
    None
}

/// HEIF/AVIF detection via the `ftyp` box's major and compatible brands.
fn detect_isobmff(b: &[u8]) -> Option<Format> {
    if b.len() < 16 || &b[4..8] != b"ftyp" {
        return None;
    }
    let size = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let end = size.min(b.len());
    if end < 16 {
        return None;
    }
    let mut brands: Vec<&[u8]> = vec![&b[8..12]];
    let mut i = 16;
    while i + 4 <= end {
        brands.push(&b[i..i + 4]);
        i += 4;
    }
    // AVIF first: AVIF files also carry the generic `mif1` brand.
    if brands.iter().any(|br| matches!(*br, b"avif" | b"avis")) {
        return Some(Format::Avif);
    }
    if brands.iter().any(|br| {
        matches!(
            *br,
            b"heic" | b"heix" | b"hevc" | b"hevx" | b"heim" | b"heis" | b"mif1" | b"msf1"
        )
    }) {
        return Some(Format::Heic);
    }
    None
}

/// SVG: optional BOM, whitespace, XML prolog, comments, processing instructions and DOCTYPE,
/// then an `<svg` root element.
fn looks_like_svg(b: &[u8]) -> bool {
    let mut s = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
    loop {
        s = trim_ascii_start(s);
        if s.starts_with(b"<?") {
            match find(s, b"?>") {
                Some(i) => s = &s[i + 2..],
                None => return false,
            }
        } else if s.starts_with(b"<!--") {
            match find(&s[4..], b"-->") {
                Some(i) => s = &s[4 + i + 3..],
                None => return false,
            }
        } else if s.len() >= 9 && s[..9].eq_ignore_ascii_case(b"<!DOCTYPE") {
            match skip_doctype(s) {
                Some(rest) => s = rest,
                None => return false,
            }
        } else {
            break;
        }
    }
    s.starts_with(b"<svg")
        && s.get(4)
            .is_some_and(|c| c.is_ascii_whitespace() || *c == b'>' || *c == b'/')
}

fn skip_doctype(s: &[u8]) -> Option<&[u8]> {
    // DOCTYPE may contain an internal subset in [...].
    let mut depth = 0usize;
    for (i, c) in s.iter().enumerate().skip(9) {
        match c {
            b'[' => depth += 1,
            b']' => depth = depth.saturating_sub(1),
            b'>' if depth == 0 => return Some(&s[i + 1..]),
            _ => {}
        }
    }
    None
}

fn trim_ascii_start(s: &[u8]) -> &[u8] {
    let n = s.iter().take_while(|c| c.is_ascii_whitespace()).count();
    &s[n..]
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Header-level facts about a source file, shown in the file list (data-model `SourceFile`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    pub format: Format,
    pub size_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_alpha: Option<bool>,
}

/// Detects the format and reads header-only facts. Never decodes pixels.
pub fn inspect(path: &Path) -> Result<SourceInfo> {
    let format = detect_format(path)?;
    let size_bytes = std::fs::metadata(path)
        .map_err(|e| ConversionError::from_read_io(&e, path))?
        .len();
    let mut info = SourceInfo {
        format,
        size_bytes,
        width: None,
        height: None,
        page_count: None,
        frame_count: None,
        has_alpha: None,
    };
    let corrupt = |e: &dyn std::fmt::Display| {
        ConversionError::for_path(ErrorKind::Corrupt, path).with_detail(e)
    };

    match format {
        Format::Jpeg | Format::Png | Format::Webp | Format::Tiff | Format::Gif => {
            let image_format = format
                .image_format()
                .ok_or_else(|| corrupt(&"no decoder"))?;
            let reader = image::ImageReader::with_format(
                std::io::BufReader::new(
                    File::open(path).map_err(|e| ConversionError::from_read_io(&e, path))?,
                ),
                image_format,
            );
            let decoder = reader.into_decoder().map_err(|e| corrupt(&e))?;
            let (w, h) = image::ImageDecoder::dimensions(&decoder);
            info.width = Some(w);
            info.height = Some(h);
            info.has_alpha = Some(image::ImageDecoder::color_type(&decoder).has_alpha());
            info.frame_count = match format {
                Format::Gif | Format::Webp | Format::Tiff => Some(count_frames(path, format)),
                _ => None,
            };
        }
        Format::Heic | Format::Avif => {
            let bytes = std::fs::read(path).map_err(|e| ConversionError::from_read_io(&e, path))?;
            let hi = heifer::read_info(&bytes).map_err(|e| corrupt(&e))?;
            info.width = Some(hi.width);
            info.height = Some(hi.height);
            info.has_alpha = Some(hi.has_alpha);
            if let Ok(file) = heifer::heifer_isobmff::HeifFile::parse(&bytes) {
                let n = file.top_level_image_ids().len();
                if n > 1 {
                    info.frame_count = u32::try_from(n).ok();
                }
            }
        }
        // Filled in by the PDF and SVG decoders' probes (US3, US4).
        Format::Pdf => info.page_count = crate::decode::probe_pdf_pages(path),
        Format::Svg => {
            if let Some((w, h)) = crate::decode::probe_svg_size(path) {
                info.width = Some(w);
                info.height = Some(h);
            }
        }
        Format::Ico => return Err(ConversionError::for_path(ErrorKind::Unsupported, path)),
    }
    Ok(info)
}

/// Number of frames (GIF, WebP) or pages (TIFF); 1 when unknown or for other formats.
pub fn count_frames(path: &Path, format: Format) -> u32 {
    let n = match format {
        Format::Gif => count_gif_frames(path),
        Format::Webp => count_webp_frames(path),
        Format::Tiff => count_tiff_pages(path),
        _ => Ok(1),
    };
    n.unwrap_or(1)
}

/// Counts GIF image descriptors by walking the block structure (no pixel decoding).
fn count_gif_frames(path: &Path) -> std::io::Result<u32> {
    let data = std::fs::read(path)?;
    let bad = || std::io::Error::from(std::io::ErrorKind::InvalidData);
    let mut i = 13; // header (6) + logical screen descriptor (7)
    let flags = *data.get(10).ok_or_else(bad)?;
    if flags & 0x80 != 0 {
        i += 3 * (1usize << ((flags & 0x07) + 1));
    }
    let mut frames = 0u32;
    let skip_sub_blocks = |mut j: usize| -> Option<usize> {
        loop {
            let len = *data.get(j)? as usize;
            j += 1;
            if len == 0 {
                return Some(j);
            }
            j += len;
        }
    };
    while let Some(&b) = data.get(i) {
        match b {
            0x2C => {
                frames += 1;
                let lflags = *data.get(i + 9).ok_or_else(bad)?;
                i += 10;
                if lflags & 0x80 != 0 {
                    i += 3 * (1usize << ((lflags & 0x07) + 1));
                }
                i += 1; // LZW minimum code size
                i = skip_sub_blocks(i).ok_or_else(bad)?;
            }
            0x21 => i = skip_sub_blocks(i + 2).ok_or_else(bad)?,
            0x3B => break,
            _ => return Err(bad()),
        }
    }
    Ok(frames.max(1))
}

/// Counts `ANMF` chunks in an animated WebP (1 for still images).
fn count_webp_frames(path: &Path) -> std::io::Result<u32> {
    let data = std::fs::read(path)?;
    let mut i = 12;
    let mut frames = 0u32;
    while i + 8 <= data.len() {
        let id = &data[i..i + 4];
        let len = u32::from_le_bytes([data[i + 4], data[i + 5], data[i + 6], data[i + 7]]) as usize;
        if id == b"ANMF" {
            frames += 1;
        }
        i += 8 + len + (len & 1);
    }
    Ok(frames.max(1))
}

/// Counts TIFF IFDs (pages) by following the IFD offset chain.
fn count_tiff_pages(path: &Path) -> std::io::Result<u32> {
    let mut f = File::open(path)?;
    let mut hdr = [0u8; 8];
    f.read_exact(&mut hdr)?;
    let le = &hdr[0..2] == b"II";
    let u16_at = |b: [u8; 2]| {
        if le {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        }
    };
    let u32_at = |b: [u8; 4]| {
        if le {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        }
    };
    let mut offset = u32_at([hdr[4], hdr[5], hdr[6], hdr[7]]) as u64;
    let file_len = f.metadata()?.len();
    let mut pages = 0u32;
    while offset != 0 && offset < file_len && pages < 10_000 {
        pages += 1;
        f.seek(SeekFrom::Start(offset))?;
        let mut n = [0u8; 2];
        f.read_exact(&mut n)?;
        let entries = u16_at(n) as u64;
        f.seek(SeekFrom::Start(offset + 2 + entries * 12))?;
        let mut next = [0u8; 4];
        f.read_exact(&mut next)?;
        let next = u32_at(next) as u64;
        if next <= offset {
            break; // loops are malformed; stop counting
        }
        offset = next;
    }
    Ok(pages.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_output_sets() {
        assert_eq!(Format::ALL.iter().filter(|f| f.is_input()).count(), 9);
        assert_eq!(Format::ALL.iter().filter(|f| f.is_output()).count(), 7);
    }

    #[test]
    fn svg_sniffing() {
        assert!(looks_like_svg(b"<svg xmlns='x'/>"));
        assert!(looks_like_svg(
            b"\xEF\xBB\xBF<?xml version='1.0'?>\n<!-- c -->\n<svg>"
        ));
        assert!(looks_like_svg(
            b"<!DOCTYPE svg PUBLIC \"x\" [ <!ENTITY a \"b\"> ]>\n<svg width='1'>"
        ));
        assert!(!looks_like_svg(b"<svgfoo>"));
        assert!(!looks_like_svg(b"<html><svg>"));
    }

    #[test]
    fn isobmff_brands() {
        let mk = |major: &[u8; 4], compat: &[&[u8; 4]]| {
            let size = 16 + 4 * compat.len();
            let mut v = (size as u32).to_be_bytes().to_vec();
            v.extend_from_slice(b"ftyp");
            v.extend_from_slice(major);
            v.extend_from_slice(&[0, 0, 0, 0]);
            for c in compat {
                v.extend_from_slice(*c);
            }
            v
        };
        assert_eq!(
            detect_bytes(&mk(b"heic", &[b"mif1", b"heic"])),
            Some(Format::Heic)
        );
        assert_eq!(
            detect_bytes(&mk(b"mif1", &[b"avif", b"miaf"])),
            Some(Format::Avif)
        );
        assert_eq!(detect_bytes(&mk(b"avif", &[b"mif1"])), Some(Format::Avif));
        assert_eq!(detect_bytes(&mk(b"isom", &[b"mp41"])), None);
    }
}
