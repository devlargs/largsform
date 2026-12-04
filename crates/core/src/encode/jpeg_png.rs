//! JPG and PNG encoding via the `image` crate, then metadata injection (FR-008, FR-015).

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder as ImgJpeg;
use image::codecs::png::{CompressionType, FilterType, PngEncoder as ImgPng};
use image::{DynamicImage, ImageEncoder};

use crate::converter::{ConversionOptions, ConvertCtx, DecodedImage, Encoder};
use crate::error::{ConversionError, ErrorKind, Result};
use crate::format::Format;
use crate::metadata::write_metadata;

pub(crate) fn encode_error(e: impl std::fmt::Display) -> ConversionError {
    ConversionError::new(ErrorKind::Internal, "the converted image").with_detail(e)
}

pub(crate) fn single(images: &[DecodedImage]) -> Result<&DecodedImage> {
    images
        .first()
        .ok_or_else(|| encode_error("no image to encode"))
}

pub struct JpegEncoder;

impl Encoder for JpegEncoder {
    fn format(&self) -> Format {
        Format::Jpeg
    }

    fn encode(
        &self,
        images: &[DecodedImage],
        opts: &ConversionOptions,
        ctx: &mut ConvertCtx,
    ) -> Result<Vec<u8>> {
        let img = single(images)?;
        // Normalization already produced RGB8 (alpha flattened on white); be defensive anyway.
        let rgb = match &img.pixels {
            DynamicImage::ImageRgb8(b) => std::borrow::Cow::Borrowed(b),
            other => std::borrow::Cow::Owned(other.to_rgb8()),
        };
        let mut buf = Vec::new();
        ImgJpeg::new_with_quality(&mut buf, opts.quality.clamp(1, 100))
            .write_image(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                image::ExtendedColorType::Rgb8,
            )
            .map_err(encode_error)?;
        ctx.progress(0.9);
        write_metadata(buf, Format::Jpeg, &img.metadata).map_err(encode_error)
    }
}

pub struct PngEncoder;

impl Encoder for PngEncoder {
    fn format(&self) -> Format {
        Format::Png
    }

    fn encode(
        &self,
        images: &[DecodedImage],
        _opts: &ConversionOptions,
        ctx: &mut ConvertCtx,
    ) -> Result<Vec<u8>> {
        let img = single(images)?;
        let mut buf = Cursor::new(Vec::new());
        let encoder =
            ImgPng::new_with_quality(&mut buf, CompressionType::Default, FilterType::Adaptive);
        img.pixels
            .write_with_encoder(encoder)
            .map_err(encode_error)?;
        ctx.progress(0.9);
        write_metadata(buf.into_inner(), Format::Png, &img.metadata).map_err(encode_error)
    }
}
