//! Lossy WebP encoding with libwebp via the `webp` crate (research R3, FR-008).

use image::DynamicImage;

use crate::converter::{ConversionOptions, ConvertCtx, DecodedImage, Encoder};
use crate::encode::jpeg_png::{encode_error, single};
use crate::error::{ConversionError, ErrorKind, Result};
use crate::format::Format;
use crate::metadata::write_metadata;

pub struct WebpEncoder;

impl Encoder for WebpEncoder {
    fn format(&self) -> Format {
        Format::Webp
    }

    fn encode(
        &self,
        images: &[DecodedImage],
        opts: &ConversionOptions,
        ctx: &mut ConvertCtx,
    ) -> Result<Vec<u8>> {
        let img = single(images)?;
        let (w, h) = (img.pixels.width(), img.pixels.height());
        if w > 16_383 || h > 16_383 {
            return Err(
                ConversionError::new(ErrorKind::TooLarge, "the image").with_detail(format!(
                    "WebP images can be at most 16383×16383 pixels (this one is {w}×{h})"
                )),
            );
        }
        let memory = match &img.pixels {
            DynamicImage::ImageRgba8(b) => {
                webp::Encoder::from_rgba(b.as_raw(), w, h).encode(f32::from(opts.quality))
            }
            DynamicImage::ImageRgb8(b) => {
                webp::Encoder::from_rgb(b.as_raw(), w, h).encode(f32::from(opts.quality))
            }
            other if other.color().has_alpha() => {
                let b = other.to_rgba8();
                webp::Encoder::from_rgba(b.as_raw(), w, h).encode(f32::from(opts.quality))
            }
            other => {
                let b = other.to_rgb8();
                webp::Encoder::from_rgb(b.as_raw(), w, h).encode(f32::from(opts.quality))
            }
        };
        ctx.progress(0.9);
        write_metadata(memory.to_vec(), Format::Webp, &img.metadata).map_err(encode_error)
    }
}
