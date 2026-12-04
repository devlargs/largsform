//! JPG, PNG, WebP, TIFF and GIF decoding via the `image` crate (research R2).

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageError, ImageReader};

use crate::converter::{ConversionOptions, ConvertCtx, DecodedImage, Decoder, NoticeKind};
use crate::error::{ConversionError, ErrorKind, Result};
use crate::format::{self, Format};
use crate::metadata::MetadataBundle;
use crate::normalize::decode_limits;

pub struct RasterDecoder {
    format: Format,
}

impl RasterDecoder {
    pub fn new(format: Format) -> Self {
        debug_assert!(matches!(
            format,
            Format::Jpeg | Format::Png | Format::Webp | Format::Tiff | Format::Gif
        ));
        Self { format }
    }
}

/// Maps `image` errors to user-facing kinds.
pub fn map_image_error(e: ImageError, path: &Path) -> ConversionError {
    let kind = match &e {
        ImageError::Limits(_) => ErrorKind::TooLarge,
        ImageError::IoError(io) => return ConversionError::from_read_io(io, path),
        ImageError::Unsupported(_) => ErrorKind::Unsupported,
        _ => ErrorKind::Corrupt,
    };
    ConversionError::for_path(kind, path).with_detail(e)
}

impl Decoder for RasterDecoder {
    fn format(&self) -> Format {
        self.format
    }

    fn decode(
        &self,
        src: &Path,
        _opts: &ConversionOptions,
        ctx: &mut ConvertCtx,
    ) -> Result<Vec<DecodedImage>> {
        let image_format = self
            .format
            .image_format()
            .ok_or_else(|| ConversionError::for_path(ErrorKind::Unsupported, src))?;
        let file = File::open(src).map_err(|e| ConversionError::from_read_io(&e, src))?;
        let mut reader = ImageReader::with_format(BufReader::new(file), image_format);
        reader.limits(decode_limits());
        let mut decoder = reader.into_decoder().map_err(|e| map_image_error(e, src))?;

        let mut metadata = MetadataBundle::default();
        if let Ok(Some(exif)) = decoder.exif_metadata() {
            metadata.set_exif_from_container(&exif);
        }
        metadata.icc = decoder.icc_profile().ok().flatten();
        metadata.xmp = decoder.xmp_metadata().ok().flatten();
        let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
        ctx.progress(0.1);

        let pixels = DynamicImage::from_decoder(decoder).map_err(|e| map_image_error(e, src))?;
        ctx.progress(1.0);

        // Only the first frame/page is converted (FR-013, edge cases).
        let frames = match self.format {
            Format::Gif | Format::Webp | Format::Tiff => format::count_frames(src, self.format),
            _ => 1,
        };
        if frames > 1 {
            ctx.notice(match self.format {
                Format::Tiff => NoticeKind::FirstImageOnly,
                _ => NoticeKind::FirstFrameOnly,
            });
        }

        let mut img = DecodedImage::new(pixels);
        img.metadata = metadata;
        img.orientation = orientation;
        Ok(vec![img])
    }
}
