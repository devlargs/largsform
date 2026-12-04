//! Shared helpers for integration tests (T029).
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use largsform_core::converter::{CancelToken, ConversionOptions, ConvertCtx};
use largsform_core::error::ConversionError;
use largsform_core::format::{detect_format, Format};
use largsform_core::job::{JobControl, JobItem, JobRunner, JobSpec};
use largsform_core::output::{NameReservations, OutputFile};
use largsform_core::registry::Registry;

pub fn samples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/samples")
}

pub fn sample(name: &str) -> PathBuf {
    samples_dir().join(name)
}

/// Sample paths grouped by detected (content) format.
pub fn fixtures() -> BTreeMap<Format, Vec<PathBuf>> {
    let mut map: BTreeMap<Format, Vec<PathBuf>> = BTreeMap::new();
    let mut entries: Vec<PathBuf> = std::fs::read_dir(samples_dir())
        .expect("samples dir")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.is_file())
        .collect();
    entries.sort();
    for p in entries {
        if let Ok(f) = detect_format(&p) {
            map.entry(f).or_default().push(p);
        }
    }
    map
}

/// Truncated (50% and 10 bytes) and bit-flipped copies of `path`, written to `dir`.
pub fn corrupt_variants(path: &Path, dir: &Path) -> Vec<PathBuf> {
    let bytes = std::fs::read(path).expect("read sample");
    let name = path
        .file_name()
        .expect("name")
        .to_string_lossy()
        .into_owned();
    let mut out = Vec::new();
    let mut write = |suffix: &str, data: &[u8]| {
        let p = dir.join(format!("{suffix}-{name}"));
        std::fs::write(&p, data).expect("write variant");
        out.push(p);
    };
    write("half", &bytes[..bytes.len() / 2]);
    write("ten", &bytes[..bytes.len().min(10)]);
    // Flip bits past the header so detection still succeeds but the payload is damaged.
    let mut flipped = bytes.clone();
    let start = (flipped.len() / 4).max(32).min(flipped.len());
    for i in (start..flipped.len()).step_by(7) {
        flipped[i] ^= 0xA5;
    }
    write("flip", &flipped);
    out
}

/// Decodes an output through an independent path and returns its dimensions.
pub fn assert_valid_output(path: &Path, format: Format) -> (u32, u32) {
    let bytes = std::fs::read(path).expect("read output");
    assert_eq!(
        largsform_core::format::detect_bytes(&bytes),
        Some(format),
        "{} is not a {format:?}",
        path.display()
    );
    match format {
        Format::Avif => {
            let img = heifer::decode(&bytes).expect("valid AVIF");
            (img.width, img.height)
        }
        Format::Jpeg | Format::Png | Format::Webp | Format::Ico | Format::Gif | Format::Tiff => {
            let img = image::load_from_memory(&bytes).expect("valid image");
            (img.width(), img.height())
        }
        other => panic!("no independent validator for {other:?} yet"),
    }
}

/// Converts one file with the default registry into `out_dir`, committing the outputs.
pub fn convert(
    src: &Path,
    target: Format,
    out_dir: &Path,
) -> Result<Vec<OutputFile>, ConversionError> {
    convert_with(
        src,
        target,
        ConversionOptions {
            output_dir: Some(out_dir.to_path_buf()),
            ..Default::default()
        },
    )
}

pub fn convert_with(
    src: &Path,
    target: Format,
    opts: ConversionOptions,
) -> Result<Vec<OutputFile>, ConversionError> {
    let registry = Registry::new();
    let input = detect_format(src)?;
    let converter = registry.converter(input, target).expect("pair registered");
    let mut ctx = ConvertCtx::new(CancelToken::new());
    let staged = converter.convert(src, &opts, &mut ctx)?;
    let mut reserved = NameReservations::new();
    staged
        .into_iter()
        .map(|s| s.commit(&mut reserved, vec![1]))
        .collect()
}

/// Runs a whole job synchronously and returns the summary.
pub fn run_job(
    items: Vec<PathBuf>,
    target: Format,
    opts: ConversionOptions,
) -> largsform_core::job::JobSummary {
    let items = items
        .into_iter()
        .enumerate()
        .map(|(i, p)| JobItem {
            source_id: i as u64 + 1,
            format: detect_format(&p).expect("detect"),
            path: p,
        })
        .collect();
    let spec = JobSpec {
        id: 1,
        items,
        target,
        options: opts,
    };
    let control = JobControl::new(&spec);
    JobRunner::new(std::sync::Arc::new(Registry::new()), None).run(&spec, &control, |_| {})
}

pub fn files_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .expect("read_dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}
