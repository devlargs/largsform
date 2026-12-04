//! Normalization between decoding and encoding (FR-006, FR-007, FR-014; research R12).
//!
//! 1. Apply orientation to the pixels and reset the EXIF orientation tag to 1.
//! 2. Flatten transparency onto white for formats without alpha (JPG).
//! 3. Reduce to 8 bits per channel unless the target keeps 16-bit (PNG).
//! 4. For targets that cannot embed an ICC profile (ICO, SVG, PDF), convert to sRGB.
//! 5. Drop metadata the target cannot carry.

use image::metadata::Orientation;
use image::{DynamicImage, GenericImageView, ImageBuffer, Rgb, Rgba};

use crate::converter::{ConvertCtx, DecodedImage, NoticeKind};
use crate::error::Result;
use crate::format::Format;
use crate::metadata;

/// Per-item allocation cap: larger images fail with "image too large" (research R15).
pub const MAX_ALLOC_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// `image` crate decoding limits used by every decoder.
pub fn decode_limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_ALLOC_BYTES);
    limits
}

/// Prepares decoded images for encoding into `target`.
pub fn prepare(
    images: Vec<DecodedImage>,
    target: Format,
    ctx: &mut ConvertCtx,
) -> Result<Vec<DecodedImage>> {
    let n = images.len().max(1) as f32;
    let mut out = Vec::with_capacity(images.len());
    for (i, mut img) in images.into_iter().enumerate() {
        ctx.check_cancelled()?;
        apply_orientation(&mut img);

        if !target.supports_alpha() && has_transparency(&img.pixels) {
            ctx.notice(NoticeKind::TransparencyFlattened);
        }

        if !target.carries_icc() {
            if let Some(icc) = img.metadata.icc.take() {
                to_srgb(&mut img.pixels, &icc);
            }
        }

        img.pixels = match target {
            Format::Jpeg => DynamicImage::ImageRgb8(flatten_on_white(&img.pixels)),
            Format::Png => keep_depth_for_png(img.pixels),
            _ => to_8bit_rgba_or_rgb(img.pixels),
        };

        if !target.carries_exif() {
            if !img.metadata.is_empty() {
                ctx.notice(NoticeKind::MetadataDropped);
            }
            img.metadata.exif = None;
            img.metadata.xmp = None;
        }
        out.push(img);
        ctx.progress((i + 1) as f32 / n);
    }
    Ok(out)
}

/// Rotates/flips pixels per the pending orientation and resets the EXIF tag to 1 (FR-007).
pub fn apply_orientation(img: &mut DecodedImage) {
    if img.orientation != Orientation::NoTransforms {
        img.pixels.apply_orientation(img.orientation);
        img.orientation = Orientation::NoTransforms;
    }
    if let Some(exif) = img.metadata.exif.as_mut() {
        if metadata::reset_orientation(exif).is_err() {
            // Unreadable EXIF could make viewers rotate the image again: drop it rather than
            // risk a wrongly rotated output.
            img.metadata.exif = None;
        }
    }
}

/// `true` when any pixel is not fully opaque.
pub fn has_transparency(img: &DynamicImage) -> bool {
    if !img.color().has_alpha() {
        return false;
    }
    match img {
        DynamicImage::ImageRgba8(b) => b.pixels().any(|p| p[3] < 255),
        DynamicImage::ImageLumaA8(b) => b.pixels().any(|p| p[1] < 255),
        DynamicImage::ImageRgba16(b) => b.pixels().any(|p| p[3] < u16::MAX),
        DynamicImage::ImageLumaA16(b) => b.pixels().any(|p| p[1] < u16::MAX),
        _ => img.pixels().any(|(_, _, p)| p[3] < 255),
    }
}

/// Composites onto a white background (FR-006).
pub fn flatten_on_white(img: &DynamicImage) -> ImageBuffer<Rgb<u8>, Vec<u8>> {
    if !img.color().has_alpha() {
        return img.to_rgb8();
    }
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    ImageBuffer::from_fn(w, h, |x, y| {
        let Rgba([r, g, b, a]) = *rgba.get_pixel(x, y);
        let a = u32::from(a);
        let blend = |c: u8| ((u32::from(c) * a + 255 * (255 - a) + 127) / 255) as u8;
        Rgb([blend(r), blend(g), blend(b)])
    })
}

fn keep_depth_for_png(img: DynamicImage) -> DynamicImage {
    match img {
        DynamicImage::ImageRgb32F(_) | DynamicImage::ImageRgba32F(_) => {
            DynamicImage::ImageRgba16(img.to_rgba16())
        }
        other => other,
    }
}

fn to_8bit_rgba_or_rgb(img: DynamicImage) -> DynamicImage {
    match img {
        DynamicImage::ImageRgb8(_) | DynamicImage::ImageRgba8(_) => img,
        ref other if other.color().has_alpha() => DynamicImage::ImageRgba8(other.to_rgba8()),
        other => DynamicImage::ImageRgb8(other.to_rgb8()),
    }
}

/// Converts pixels from the embedded profile `icc` to sRGB (research R12). If the profile
/// cannot be parsed or is already sRGB, pixels are left unchanged.
pub fn to_srgb(img: &mut DynamicImage, icc: &[u8]) {
    let Some(input) = qcms::Profile::new_from_slice(icc, false) else {
        return;
    };
    if input.is_sRGB() {
        return;
    }
    let output = qcms::Profile::new_sRGB();
    let Some(transform) = qcms::Transform::new(
        &input,
        &output,
        qcms::DataType::RGBA8,
        qcms::Intent::default(),
    ) else {
        return;
    };
    let mut rgba = img.to_rgba8();
    transform.apply(rgba.as_mut());
    *img = DynamicImage::ImageRgba8(rgba);
}

/// Heuristic for "photographic" content: more than 4,096 distinct colors in a sample of up to
/// 64k pixels (research R9). Used to warn before tracing to SVG.
pub fn is_photographic(img: &DynamicImage) -> bool {
    use std::collections::HashSet;
    let (w, h) = img.dimensions();
    let total = u64::from(w) * u64::from(h);
    if total == 0 {
        return false;
    }
    let step = ((total / 65_536).max(1) as f64).sqrt().ceil() as u32;
    let rgb = img.to_rgb8();
    let mut colors = HashSet::new();
    for y in (0..h).step_by(step as usize) {
        for x in (0..w).step_by(step as usize) {
            let p = rgb.get_pixel(x, y);
            colors.insert((p[0], p[1], p[2]));
            if colors.len() > 4096 {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::converter::CancelToken;

    #[test]
    fn flattens_transparent_pixels_to_white() {
        let mut img = image::RgbaImage::new(2, 1);
        img.put_pixel(0, 0, Rgba([0, 0, 0, 0]));
        img.put_pixel(1, 0, Rgba([10, 20, 30, 255]));
        let out = flatten_on_white(&DynamicImage::ImageRgba8(img));
        assert_eq!(out.get_pixel(0, 0), &Rgb([255, 255, 255]));
        assert_eq!(out.get_pixel(1, 0), &Rgb([10, 20, 30]));
    }

    #[test]
    fn orientation_rotates_and_resets_tag() {
        let mut d = DecodedImage::new(DynamicImage::new_rgb8(4, 2));
        d.orientation = Orientation::Rotate90;
        d.metadata.exif = Some(crate::metadata::tests_support::exif_with_orientation(6));
        apply_orientation(&mut d);
        assert_eq!(d.pixels.dimensions(), (2, 4));
        assert_eq!(
            d.metadata
                .exif
                .as_deref()
                .and_then(crate::metadata::read_orientation),
            Some(1)
        );
    }

    #[test]
    fn jpeg_target_gets_rgb8_and_notice() {
        let mut img = image::RgbaImage::new(1, 1);
        img.put_pixel(0, 0, Rgba([0, 0, 0, 10]));
        let mut ctx = ConvertCtx::new(CancelToken::new());
        let out = prepare(
            vec![DecodedImage::new(DynamicImage::ImageRgba8(img))],
            Format::Jpeg,
            &mut ctx,
        )
        .expect("prepare");
        assert!(matches!(out[0].pixels, DynamicImage::ImageRgb8(_)));
        assert!(ctx.notices().contains(&NoticeKind::TransparencyFlattened));
    }

    #[test]
    fn photographic_heuristic() {
        let flat = DynamicImage::new_rgb8(256, 256);
        assert!(!is_photographic(&flat));
        let noisy = DynamicImage::ImageRgb8(ImageBuffer::from_fn(256, 256, |x, y| {
            Rgb([
                (x * 7 % 256) as u8,
                (y * 13 % 256) as u8,
                ((x ^ y) % 256) as u8,
            ])
        }));
        assert!(is_photographic(&noisy));
    }
}
