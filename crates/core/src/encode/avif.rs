//! AVIF encoding with `ravif` (pure Rust rav1e), research R4. EXIF is embedded (FR-015);
//! colors are converted to sRGB beforehand because ravif cannot embed ICC profiles (R12).

use image::DynamicImage;

use crate::converter::{ConversionOptions, ConvertCtx, DecodedImage, Encoder};
use crate::encode::jpeg_png::{encode_error, single};
use crate::error::Result;
use crate::format::Format;

/// rav1e speed preset (1 = slowest/best … 10 = fastest), chosen by the T039 benchmark.
pub const AVIF_SPEED: u8 = 8;

pub struct AvifEncoder;

impl Encoder for AvifEncoder {
    fn format(&self) -> Format {
        Format::Avif
    }

    fn encode(
        &self,
        images: &[DecodedImage],
        opts: &ConversionOptions,
        ctx: &mut ConvertCtx,
    ) -> Result<Vec<u8>> {
        let img = single(images)?;
        let q = f32::from(opts.quality.clamp(1, 100));
        let mut encoder = ravif::Encoder::new()
            .with_quality(q)
            .with_alpha_quality(q)
            .with_speed(AVIF_SPEED)
            .with_num_threads(None);
        if let Some(exif) = &img.metadata.exif {
            encoder = encoder.with_exif(exif.clone());
        }
        ctx.progress(0.05);
        let (w, h) = (img.pixels.width() as usize, img.pixels.height() as usize);
        let encoded = if img.pixels.color().has_alpha() {
            let rgba = match &img.pixels {
                DynamicImage::ImageRgba8(b) => std::borrow::Cow::Borrowed(b),
                other => std::borrow::Cow::Owned(other.to_rgba8()),
            };
            let px: Vec<ravif::RGBA8> = rgba
                .as_raw()
                .chunks_exact(4)
                .map(|p| ravif::RGBA8::new(p[0], p[1], p[2], p[3]))
                .collect();
            encoder.encode_rgba(ravif::Img::new(px.as_slice(), w, h))
        } else {
            let rgb = match &img.pixels {
                DynamicImage::ImageRgb8(b) => std::borrow::Cow::Borrowed(b),
                other => std::borrow::Cow::Owned(other.to_rgb8()),
            };
            let px: Vec<ravif::RGB8> = rgb
                .as_raw()
                .chunks_exact(3)
                .map(|p| ravif::RGB8::new(p[0], p[1], p[2]))
                .collect();
            encoder.encode_rgb(ravif::Img::new(px.as_slice(), w, h))
        }
        .map_err(encode_error)?;
        ctx.progress(1.0);
        Ok(encoded.avif_file)
    }
}
