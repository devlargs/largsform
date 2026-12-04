//! Encoders: normalized [`DecodedImage`](crate::converter::DecodedImage)s → output file bytes.

pub mod avif;
pub mod jpeg_png;
pub mod webp;

use std::sync::Arc;

use crate::converter::Encoder;

/// Every encoder available in this build.
pub fn all() -> Vec<Arc<dyn Encoder>> {
    vec![
        Arc::new(jpeg_png::JpegEncoder),
        Arc::new(jpeg_png::PngEncoder),
        Arc::new(webp::WebpEncoder),
        Arc::new(avif::AvifEncoder),
    ]
}
