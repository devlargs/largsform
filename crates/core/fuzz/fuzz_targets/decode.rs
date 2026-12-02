//! Every registered decoder must return Ok or Err on arbitrary input, never panic
//! (Constitution I, research R15).
#![no_main]

use std::io::Write;

use largsform_core::converter::{CancelToken, ConversionOptions, ConvertCtx};
use largsform_core::registry::Registry;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let registry = Registry::new();
    let Ok(mut file) = tempfile::NamedTempFile::new() else { return };
    if file.write_all(data).is_err() {
        return;
    }
    let opts = ConversionOptions::default();
    for format in largsform_core::format::Format::ALL {
        if let Some(decoder) = registry.decoder(format) {
            let mut ctx = ConvertCtx::new(CancelToken::new());
            let _ = decoder.decode(file.path(), &opts, &mut ctx);
        }
    }
});
