//! The common converter interface (Constitution III, contracts/core-api.md) and the generic
//! decoder → normalizer → encoder pipeline (research R1).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::metadata::Orientation;
use image::DynamicImage;
use serde::Serialize;

use crate::error::{ConversionError, ErrorKind, Result};
use crate::format::Format;
use crate::metadata::MetadataBundle;
use crate::output::{StagedOutput, StagingJournal};

// ---------------------------------------------------------------------------------------------
// Cancellation
// ---------------------------------------------------------------------------------------------

/// Cooperative cancellation flag. A child token is cancelled when either it or its parent is.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    own: Arc<AtomicBool>,
    parent: Option<Arc<AtomicBool>>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    /// A token that is also cancelled when `self` is (per-item token inside a job).
    pub fn child(&self) -> Self {
        Self {
            own: Arc::new(AtomicBool::new(false)),
            parent: Some(self.own.clone()),
        }
    }

    pub fn cancel(&self) {
        self.own.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.own.load(Ordering::SeqCst)
            || self
                .parent
                .as_ref()
                .is_some_and(|p| p.load(Ordering::SeqCst))
    }
}

// ---------------------------------------------------------------------------------------------
// Notices and options
// ---------------------------------------------------------------------------------------------

/// Things the user should be told about a conversion (spec FR-013, FR-016, edge cases).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NoticeKind {
    TransparencyFlattened,
    StylizedTrace,
    MetadataDropped,
    FirstFrameOnly,
    FirstImageOnly,
    ExternalSvgResourcesSkipped,
}

/// Which options apply to a conversion pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OptionKind {
    Quality,
    PdfDpi,
    SvgScale,
    PdfLayout,
}

/// Rendering resolution for PDF input (FR-010).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PdfDpi {
    Dpi72,
    #[default]
    Dpi150,
    Dpi300,
}

impl PdfDpi {
    pub fn from_value(v: u32) -> Option<Self> {
        match v {
            72 => Some(Self::Dpi72),
            150 => Some(Self::Dpi150),
            300 => Some(Self::Dpi300),
            _ => None,
        }
    }
    pub fn value(self) -> u32 {
        match self {
            Self::Dpi72 => 72,
            Self::Dpi150 => 150,
            Self::Dpi300 => 300,
        }
    }
}

/// Render scale for SVG input (FR-012).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SvgScale {
    #[default]
    X1,
    X2,
    X4,
}

impl SvgScale {
    pub fn from_value(v: u32) -> Option<Self> {
        match v {
            1 => Some(Self::X1),
            2 => Some(Self::X2),
            4 => Some(Self::X4),
            _ => None,
        }
    }
    pub fn factor(self) -> f32 {
        match self {
            Self::X1 => 1.0,
            Self::X2 => 2.0,
            Self::X4 => 4.0,
        }
    }
}

/// How multiple images become PDF output (FR-009).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PdfLayout {
    #[default]
    Combine,
    Separate,
}

/// Options for a conversion job (data-model `ConversionOptions`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionOptions {
    /// Lossy quality, 1–100 (FR-008).
    pub quality: u8,
    pub pdf_dpi: PdfDpi,
    pub svg_scale: SvgScale,
    pub pdf_layout: PdfLayout,
    /// `None` = each source's own folder (FR-017).
    pub output_dir: Option<PathBuf>,
}

impl Default for ConversionOptions {
    fn default() -> Self {
        Self {
            quality: 90,
            pdf_dpi: PdfDpi::default(),
            svg_scale: SvgScale::default(),
            pdf_layout: PdfLayout::default(),
            output_dir: None,
        }
    }
}

impl ConversionOptions {
    /// Validates ranges. Returns a message suitable for an `InvalidOptions` IPC error.
    pub fn validate(&self) -> std::result::Result<(), String> {
        if !(1..=100).contains(&self.quality) {
            return Err(format!(
                "Quality must be between 1 and 100 (got {}).",
                self.quality
            ));
        }
        Ok(())
    }

    /// The folder outputs for `src` are written to.
    pub fn output_dir_for(&self, src: &Path) -> PathBuf {
        match &self.output_dir {
            Some(dir) => dir.clone(),
            None => src
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from(".")),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Decoded intermediate
// ---------------------------------------------------------------------------------------------

/// One decoded image (or PDF page) on its way to an encoder (data-model "Decoded intermediate").
#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub pixels: DynamicImage,
    pub metadata: MetadataBundle,
    /// The EXIF orientation still to apply. `NoTransforms` when the decoder already applied it
    /// (e.g. HEIF `irot`/`imir`), in which case the EXIF tag is only reset.
    pub orientation: Orientation,
    /// 1-based page number when the source is a multi-page document.
    pub page: Option<u32>,
    /// Pixel density, when known (used to size PDF pages).
    pub dpi: Option<(f32, f32)>,
}

impl DecodedImage {
    pub fn new(pixels: DynamicImage) -> Self {
        Self {
            pixels,
            metadata: MetadataBundle::default(),
            orientation: Orientation::NoTransforms,
            page: None,
            dpi: None,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Context: progress, cancellation, notices, staging
// ---------------------------------------------------------------------------------------------

type ProgressFn = Box<dyn FnMut(f32) + Send>;

/// Per-conversion context passed through every stage.
pub struct ConvertCtx {
    cancel: CancelToken,
    progress: Option<ProgressFn>,
    notices: Vec<NoticeKind>,
    journal: Option<Arc<StagingJournal>>,
    stage_base: f32,
    stage_span: f32,
    last_sent: Option<Instant>,
    last_value: f32,
}

/// Progress updates are throttled to at most 10 per second (research R15).
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

impl ConvertCtx {
    pub fn new(cancel: CancelToken) -> Self {
        Self {
            cancel,
            progress: None,
            notices: Vec::new(),
            journal: None,
            stage_base: 0.0,
            stage_span: 1.0,
            last_sent: None,
            last_value: 0.0,
        }
    }

    #[must_use]
    pub fn with_progress(mut self, f: impl FnMut(f32) + Send + 'static) -> Self {
        self.progress = Some(Box::new(f));
        self
    }

    #[must_use]
    pub fn with_journal(mut self, journal: Option<Arc<StagingJournal>>) -> Self {
        self.journal = journal;
        self
    }

    pub fn journal(&self) -> Option<Arc<StagingJournal>> {
        self.journal.clone()
    }

    pub fn cancel_token(&self) -> &CancelToken {
        &self.cancel
    }

    /// `Err(Cancelled)` once the conversion (or its job) has been cancelled.
    pub fn check_cancelled(&self) -> Result<()> {
        if self.cancel.is_cancelled() {
            Err(ConversionError::cancelled())
        } else {
            Ok(())
        }
    }

    /// Reports progress within the current stage (0..=1).
    pub fn progress(&mut self, fraction: f32) {
        let overall =
            (self.stage_base + self.stage_span * fraction.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let now = Instant::now();
        let due = self
            .last_sent
            .is_none_or(|t| now.duration_since(t) >= PROGRESS_INTERVAL);
        if (due || overall >= 1.0) && overall > self.last_value {
            if let Some(f) = self.progress.as_mut() {
                f(overall);
            }
            self.last_sent = Some(now);
            self.last_value = overall;
        }
    }

    /// Sets the overall progress range covered by the next stage.
    pub fn set_stage(&mut self, base: f32, span: f32) {
        self.stage_base = base;
        self.stage_span = span;
    }

    pub fn notice(&mut self, n: NoticeKind) {
        if !self.notices.contains(&n) {
            self.notices.push(n);
        }
    }

    pub fn notices(&self) -> &[NoticeKind] {
        &self.notices
    }

    pub fn take_notices(&mut self) -> Vec<NoticeKind> {
        std::mem::take(&mut self.notices)
    }
}

// ---------------------------------------------------------------------------------------------
// Traits
// ---------------------------------------------------------------------------------------------

/// A complete conversion from one input format to one output format.
pub trait Converter: Send + Sync {
    fn input(&self) -> Format;
    fn output(&self) -> Format;
    /// Decodes, normalizes and encodes `src` into staged (not yet committed) outputs.
    fn convert(
        &self,
        src: &Path,
        opts: &ConversionOptions,
        ctx: &mut ConvertCtx,
    ) -> Result<Vec<StagedOutput>>;
}

/// Reads one input format into normalized-ready images.
pub trait Decoder: Send + Sync {
    fn format(&self) -> Format;
    fn decode(
        &self,
        src: &Path,
        opts: &ConversionOptions,
        ctx: &mut ConvertCtx,
    ) -> Result<Vec<DecodedImage>>;
}

/// Writes one output format.
pub trait Encoder: Send + Sync {
    fn format(&self) -> Format;
    /// `true` when all decoded images go into one output file (PDF). Otherwise each image
    /// becomes its own file.
    fn multi_image(&self) -> bool {
        false
    }
    /// Encodes `images` (exactly one unless `multi_image`) into the output file's bytes.
    fn encode(
        &self,
        images: &[DecodedImage],
        opts: &ConversionOptions,
        ctx: &mut ConvertCtx,
    ) -> Result<Vec<u8>>;
}

// ---------------------------------------------------------------------------------------------
// Pipeline
// ---------------------------------------------------------------------------------------------

/// Generic converter: `Decoder` → [`crate::normalize::prepare`] → `Encoder`.
pub struct PipelineConverter {
    decoder: Arc<dyn Decoder>,
    encoder: Arc<dyn Encoder>,
}

impl PipelineConverter {
    pub fn new(decoder: Arc<dyn Decoder>, encoder: Arc<dyn Encoder>) -> Self {
        Self { decoder, encoder }
    }

    pub fn decoder(&self) -> &Arc<dyn Decoder> {
        &self.decoder
    }

    pub fn encoder(&self) -> &Arc<dyn Encoder> {
        &self.encoder
    }
}

/// Stage weights: decode 0.45, normalize 0.10, encode 0.45 (research R1).
const DECODE_SPAN: f32 = 0.45;
const NORMALIZE_SPAN: f32 = 0.10;
const ENCODE_SPAN: f32 = 0.45;

impl Converter for PipelineConverter {
    fn input(&self) -> Format {
        self.decoder.format()
    }

    fn output(&self) -> Format {
        self.encoder.format()
    }

    fn convert(
        &self,
        src: &Path,
        opts: &ConversionOptions,
        ctx: &mut ConvertCtx,
    ) -> Result<Vec<StagedOutput>> {
        let target = self.encoder.format();
        ctx.check_cancelled()?;

        ctx.set_stage(0.0, DECODE_SPAN);
        let images = self.decoder.decode(src, opts, ctx)?;
        if images.is_empty() {
            return Err(ConversionError::for_path(ErrorKind::Corrupt, src)
                .with_detail("the file contains no images"));
        }
        ctx.check_cancelled()?;

        ctx.set_stage(DECODE_SPAN, NORMALIZE_SPAN);
        let images = crate::normalize::prepare(images, target, ctx)?;
        ctx.progress(1.0);
        ctx.check_cancelled()?;

        let dir = opts.output_dir_for(src);
        let stem = output_stem(src);
        let groups: Vec<&[DecodedImage]> = if self.encoder.multi_image() {
            vec![images.as_slice()]
        } else {
            images.chunks(1).collect()
        };

        let total = groups.len() as f32;
        let mut staged = Vec::with_capacity(groups.len());
        for (i, group) in groups.into_iter().enumerate() {
            ctx.check_cancelled()?;
            ctx.set_stage(
                DECODE_SPAN + NORMALIZE_SPAN + ENCODE_SPAN * (i as f32 / total),
                ENCODE_SPAN / total,
            );
            let bytes = self.encoder.encode(group, opts, ctx)?;
            ctx.check_cancelled()?;
            let page = if self.encoder.multi_image() {
                None
            } else {
                group[0].page
            };
            let mut out = StagedOutput::create(&dir, &stem, page, target, ctx.journal())?;
            out.write_all(&bytes)?;
            staged.push(out);
        }
        ctx.set_stage(0.0, 1.0);
        ctx.progress(1.0);
        Ok(staged)
    }
}

/// The base name used for outputs of `src` (file stem, or "converted" when it has none).
pub fn output_stem(src: &Path) -> String {
    src.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "converted".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn child_tokens_follow_parent() {
        let job = CancelToken::new();
        let item = job.child();
        let other = job.child();
        item.cancel();
        assert!(item.is_cancelled());
        assert!(!other.is_cancelled());
        assert!(!job.is_cancelled());
        job.cancel();
        assert!(other.is_cancelled());
    }

    #[test]
    fn progress_is_monotonic_and_throttled() {
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let s = seen.clone();
        let mut ctx = ConvertCtx::new(CancelToken::new())
            .with_progress(move |p| s.lock().expect("lock").push(p));
        ctx.set_stage(0.0, 0.5);
        for i in 0..1000 {
            ctx.progress(i as f32 / 1000.0);
        }
        ctx.set_stage(0.0, 1.0);
        ctx.progress(1.0);
        let seen = seen.lock().expect("lock");
        assert!(seen.len() <= 3, "throttled: {seen:?}");
        assert!(seen.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(seen.last().copied(), Some(1.0));
    }

    #[test]
    fn options_defaults_and_validation() {
        let o = ConversionOptions::default();
        assert_eq!(o.quality, 90);
        assert_eq!(o.pdf_dpi.value(), 150);
        assert_eq!(o.svg_scale, SvgScale::X1);
        assert_eq!(o.pdf_layout, PdfLayout::Combine);
        assert!(o.validate().is_ok());
        assert!(ConversionOptions {
            quality: 0,
            ..o.clone()
        }
        .validate()
        .is_err());
        assert!(ConversionOptions { quality: 101, ..o }.validate().is_err());
    }
}
