//! Decoders: input format → [`DecodedImage`]s ready for normalization.

use std::path::Path;
use std::sync::Arc;

use crate::converter::Decoder;

/// Every decoder available in this build.
pub fn all() -> Vec<Arc<dyn Decoder>> {
    Vec::new()
}

/// Page count of a PDF without rendering it (`None` when PDF support is unavailable).
pub fn probe_pdf_pages(_path: &Path) -> Option<u32> {
    None
}

/// Declared size of an SVG without rendering it.
pub fn probe_svg_size(_path: &Path) -> Option<(u32, u32)> {
    None
}
