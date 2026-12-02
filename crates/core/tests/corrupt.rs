//! T041: damaged inputs fail cleanly (Corrupt/Unsupported), never panic, and leave no files.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

mod common;

use std::panic::{catch_unwind, AssertUnwindSafe};

use common::{corrupt_variants, files_in, fixtures};
use largsform_core::converter::{CancelToken, ConversionOptions, ConvertCtx};
use largsform_core::error::ErrorKind;
use largsform_core::format::detect_format;
use largsform_core::registry::Registry;

#[test]
fn corrupt_inputs_fail_cleanly() {
    let registry = Registry::new();
    let scratch = tempfile::tempdir().expect("tempdir");
    let mut checked = 0;
    for (format, paths) in fixtures() {
        if !registry.can_read(format) {
            continue;
        }
        for sample in paths {
            for variant in corrupt_variants(&sample, scratch.path()) {
                // A damaged header may change the detected format, or fail detection.
                let Ok(detected) = detect_format(&variant) else {
                    continue;
                };
                for cap in registry.targets_for(detected) {
                    let out = tempfile::tempdir().expect("tempdir");
                    let opts = ConversionOptions {
                        output_dir: Some(out.path().to_path_buf()),
                        ..Default::default()
                    };
                    let converter = registry.converter(detected, cap.output).expect("pair");
                    let result = catch_unwind(AssertUnwindSafe(|| {
                        let mut ctx = ConvertCtx::new(CancelToken::new());
                        converter
                            .convert(&variant, &opts, &mut ctx)
                            .map(|staged| staged.len())
                    }));
                    let result = result.unwrap_or_else(|_| {
                        panic!("panic converting {} → {:?}", variant.display(), cap.output)
                    });
                    // Bit flips in pixel data can still decode; truncation must not crash.
                    if let Err(e) = result {
                        assert!(
                            matches!(
                                e.kind,
                                ErrorKind::Corrupt | ErrorKind::Unsupported | ErrorKind::TooLarge
                            ),
                            "{} → {:?}: unexpected {:?} ({:?})",
                            variant.display(),
                            cap.output,
                            e.kind,
                            e.detail
                        );
                    }
                    // Uncommitted staged outputs were dropped: nothing remains.
                    assert!(
                        files_in(out.path()).is_empty(),
                        "leftover files for {}",
                        variant.display()
                    );
                    checked += 1;
                }
            }
        }
    }
    println!("{checked} corrupt conversions checked");
    assert!(checked > 0);
}
