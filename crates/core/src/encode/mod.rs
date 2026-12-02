//! Encoders: normalized [`DecodedImage`]s → output file bytes.

use std::sync::Arc;

use crate::converter::Encoder;

/// Every encoder available in this build.
pub fn all() -> Vec<Arc<dyn Encoder>> {
    Vec::new()
}
