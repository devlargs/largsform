//! Decoders: input format → [`DecodedImage`]s ready for normalization.

pub mod heif;
pub mod raster;

use std::path::Path;
use std::sync::Arc;

use crate::converter::Decoder;
use crate::format::Format;

/// Every decoder available in this build.
pub fn all() -> Vec<Arc<dyn Decoder>> {
    vec![
        Arc::new(raster::RasterDecoder::new(Format::Jpeg)),
        Arc::new(raster::RasterDecoder::new(Format::Png)),
        Arc::new(raster::RasterDecoder::new(Format::Webp)),
        Arc::new(raster::RasterDecoder::new(Format::Tiff)),
        Arc::new(raster::RasterDecoder::new(Format::Gif)),
        Arc::new(heif::HeifDecoder::new(Format::Heic)),
        Arc::new(heif::HeifDecoder::new(Format::Avif)),
    ]
}

/// Page count of a PDF without rendering it (`None` when PDF support is unavailable).
pub fn probe_pdf_pages(_path: &Path) -> Option<u32> {
    None
}

/// Declared size of an SVG without rendering it.
pub fn probe_svg_size(_path: &Path) -> Option<(u32, u32)> {
    None
}
