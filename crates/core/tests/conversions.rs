//! T040: the generated conversion matrix. Every registered pair converts every sample of its
//! input format; outputs decode independently, keep display dimensions, and sources are untouched.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

mod common;

use common::{assert_valid_output, convert, fixtures};
use largsform_core::format::inspect;
use largsform_core::registry::Registry;

/// Display size of a sample (after EXIF orientation).
fn display_size(path: &std::path::Path) -> (u32, u32) {
    let info = inspect(path).expect("inspect");
    let (w, h) = (info.width.expect("w"), info.height.expect("h"));
    if path
        .file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with("rotated-6"))
    {
        (h, w)
    } else {
        (w, h)
    }
}

#[test]
fn every_registered_pair_converts_every_sample() {
    let registry = Registry::new();
    let samples = fixtures();
    let mut pairs_ok = 0;
    let mut conversions = 0;
    let pairs: Vec<_> = registry.pairs().collect();
    for &(input, output) in &pairs {
        let Some(paths) = samples.get(&input) else {
            panic!("no sample for registered input {input:?}");
        };
        for src in paths {
            let before = std::fs::read(src).expect("read");
            let mtime = std::fs::metadata(src)
                .and_then(|m| m.modified())
                .expect("mtime");
            let dir = tempfile::tempdir().expect("tempdir");
            let outputs = convert(src, output, dir.path())
                .unwrap_or_else(|e| panic!("{} → {output:?}: {e} ({:?})", src.display(), e.detail));
            assert!(!outputs.is_empty());
            for o in &outputs {
                let size = assert_valid_output(&o.path, output);
                if output != largsform_core::format::Format::Ico {
                    assert_eq!(size, display_size(src), "{} → {output:?}", src.display());
                }
            }
            assert_eq!(std::fs::read(src).expect("read"), before, "source modified");
            assert_eq!(
                std::fs::metadata(src)
                    .and_then(|m| m.modified())
                    .expect("mtime"),
                mtime
            );
            conversions += 1;
        }
        pairs_ok += 1;
    }
    println!(
        "{pairs_ok}/{} pairs OK ({conversions} conversions)",
        pairs.len()
    );
    assert_eq!(pairs_ok, pairs.len());
}

#[test]
fn us1_registry_targets() {
    use largsform_core::format::Format::*;
    let r = Registry::new();
    let outs = |f| {
        r.targets_for(f)
            .into_iter()
            .map(|c| c.output)
            .collect::<Vec<_>>()
    };
    for f in [Jpeg, Png, Webp, Avif] {
        assert!(outs(Tiff).contains(&f), "TIFF → {f:?}");
    }
    assert!(!outs(Jpeg).contains(&Jpeg));
    for input in [Heic, Webp, Avif, Jpeg, Png, Tiff, Gif] {
        assert!(r.can_read(input), "{input:?}");
    }
}
