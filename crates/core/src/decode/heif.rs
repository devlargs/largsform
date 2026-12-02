//! HEIC/HEIF and AVIF decoding with `heifer`: pure Rust HEVC and AV1, no system libraries
//! (research R5, decided by the T038 spike).

use std::path::Path;

use image::{DynamicImage, ImageBuffer, Rgb, Rgba};

use crate::converter::{ConversionOptions, ConvertCtx, DecodedImage, Decoder, NoticeKind};
use crate::error::{ConversionError, ErrorKind, Result};
use crate::format::Format;
use crate::metadata::MetadataBundle;
use crate::normalize::MAX_ALLOC_BYTES;

pub struct HeifDecoder {
    format: Format,
}

impl HeifDecoder {
    pub fn new(format: Format) -> Self {
        debug_assert!(matches!(format, Format::Heic | Format::Avif));
        Self { format }
    }
}

fn map_heif_error(e: &heifer::Error, path: &Path) -> ConversionError {
    let text = e.to_string();
    let lower = text.to_lowercase();
    let kind = if lower.contains("too large") || lower.contains("limit") || lower.contains("pixels")
    {
        ErrorKind::TooLarge
    } else if lower.contains("unsupported") {
        ErrorKind::Unsupported
    } else {
        ErrorKind::Corrupt
    };
    ConversionError::for_path(kind, path).with_detail(text)
}

/// Converts heifer's RGBA samples (`bit_depth` significant bits) into a `DynamicImage`.
pub fn to_dynamic(img: heifer::Image) -> DynamicImage {
    let (w, h) = (img.width, img.height);
    if img.bit_depth <= 8 {
        let shift = 8 - img.bit_depth.max(1);
        let px = |v: u16| ((v << shift).min(255)) as u8;
        if img.has_alpha {
            let data: Vec<u8> = img.data.iter().map(|&v| px(v)).collect();
            ImageBuffer::<Rgba<u8>, _>::from_raw(w, h, data)
                .map(DynamicImage::ImageRgba8)
                .unwrap_or_else(|| DynamicImage::new_rgba8(w, h))
        } else {
            let data: Vec<u8> = img
                .data
                .chunks_exact(4)
                .flat_map(|p| [px(p[0]), px(p[1]), px(p[2])])
                .collect();
            ImageBuffer::<Rgb<u8>, _>::from_raw(w, h, data)
                .map(DynamicImage::ImageRgb8)
                .unwrap_or_else(|| DynamicImage::new_rgb8(w, h))
        }
    } else {
        // Scale N-bit samples to the full 16-bit range by bit replication.
        let bits = u32::from(img.bit_depth.min(16));
        let scale = |v: u16| -> u16 {
            let v = u32::from(v);
            ((v << (16 - bits)) | (v >> (2 * bits).saturating_sub(16).min(15))) as u16
        };
        if img.has_alpha {
            let data: Vec<u16> = img.data.iter().map(|&v| scale(v)).collect();
            ImageBuffer::<Rgba<u16>, _>::from_raw(w, h, data)
                .map(DynamicImage::ImageRgba16)
                .unwrap_or_else(|| DynamicImage::new_rgba16(w, h))
        } else {
            let data: Vec<u16> = img
                .data
                .chunks_exact(4)
                .flat_map(|p| [scale(p[0]), scale(p[1]), scale(p[2])])
                .collect();
            ImageBuffer::<Rgb<u16>, _>::from_raw(w, h, data)
                .map(DynamicImage::ImageRgb16)
                .unwrap_or_else(|| DynamicImage::new_rgb16(w, h))
        }
    }
}

impl Decoder for HeifDecoder {
    fn format(&self) -> Format {
        self.format
    }

    fn decode(
        &self,
        src: &Path,
        _opts: &ConversionOptions,
        ctx: &mut ConvertCtx,
    ) -> Result<Vec<DecodedImage>> {
        let bytes = std::fs::read(src).map_err(|e| ConversionError::from_read_io(&e, src))?;
        ctx.progress(0.05);

        if let Ok(file) = heifer::heifer_isobmff::HeifFile::parse(&bytes) {
            if file.top_level_image_ids().len() > 1 {
                ctx.notice(NoticeKind::FirstImageOnly);
            }
        }

        // RGBA16 needs 8 bytes per pixel; keep the same 2 GiB budget as other decoders.
        let options = heifer::Options::new().with_max_pixels(MAX_ALLOC_BYTES / 8);
        let image =
            heifer::decode_with_options(&bytes, &options).map_err(|e| map_heif_error(&e, src))?;
        ctx.check_cancelled()?;
        ctx.progress(0.9);

        let mut metadata = MetadataBundle::default();
        if let Ok(meta) = heifer::read_metadata(&bytes) {
            if let Some(exif) = meta.exif {
                metadata.set_exif_from_container(&exif);
            }
            metadata.icc = meta.icc_profile;
            metadata.xmp = meta.xmp;
        }

        // heifer applies the HEIF rotation/mirror (irot/imir) while decoding; HEIF ignores the
        // EXIF orientation, so normalization only resets the tag (FR-007).
        let mut img = DecodedImage::new(to_dynamic(image));
        img.metadata = metadata;
        ctx.progress(1.0);
        Ok(vec![img])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_bit_samples_scale_to_full_range() {
        let img = heifer::Image {
            width: 1,
            height: 1,
            bit_depth: 10,
            has_alpha: false,
            data: vec![1023, 0, 512, 1023],
        };
        let DynamicImage::ImageRgb16(b) = to_dynamic(img) else {
            panic!("expected rgb16")
        };
        let p = b.get_pixel(0, 0);
        assert_eq!(p[0], u16::MAX);
        assert_eq!(p[1], 0);
        assert!((32_700..=32_900).contains(&p[2]), "{}", p[2]);
    }

    #[test]
    fn eight_bit_with_alpha() {
        let img = heifer::Image {
            width: 1,
            height: 1,
            bit_depth: 8,
            has_alpha: true,
            data: vec![255, 128, 0, 64],
        };
        let DynamicImage::ImageRgba8(b) = to_dynamic(img) else {
            panic!("expected rgba8")
        };
        assert_eq!(b.get_pixel(0, 0).0, [255, 128, 0, 64]);
    }
}
