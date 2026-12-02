# Contract: `largsform-core` public Rust API

The conversion library is independent of Tauri (Constitution III). This is its public surface.
Everything else is private to the crate. The signatures are normative; the bodies are written
during implementation.

```rust
// ---- formats ----
pub enum Format { Jpeg, Png, Webp, Avif, Heic, Tiff, Gif, Svg, Pdf, Ico }
impl Format {
    pub fn is_input(self) -> bool;
    pub fn is_output(self) -> bool;
    pub fn extension(self) -> &'static str;           // "jpg", "png", ...
}

/// Content-based detection (reads at most 4 KiB). FR-002.
pub fn detect_format(path: &Path) -> Result<Format, ConversionError>;
/// Header-only inspection for the file list (no full decode).
pub fn inspect(path: &Path) -> Result<SourceInfo, ConversionError>;

// ---- registry / capabilities ----
pub struct Registry { /* decoders × encoders */ }
impl Registry {
    pub fn new() -> Self;                                  // builds all 57 pairs
    pub fn targets_for(&self, input: Format) -> Vec<Capability>;
    pub fn converter(&self, input: Format, output: Format) -> Option<&dyn Converter>;
}
pub struct Capability { pub output: Format, pub options: Vec<OptionKind>, pub notices: Vec<NoticeKind> }

// ---- converter trait (Constitution III) ----
pub trait Converter: Send + Sync {
    fn input(&self) -> Format;
    fn output(&self) -> Format;
    /// Decode + normalize + encode one source into staged (not yet persisted) outputs.
    fn convert(&self, src: &Path, opts: &ConversionOptions, ctx: &mut ConvertCtx)
        -> Result<Vec<StagedOutput>, ConversionError>;
}

// Internal building blocks (pub(crate)); new formats plug in here.
pub(crate) trait Decoder: Send + Sync {
    fn format(&self) -> Format;
    fn decode(&self, src: &Path, opts: &ConversionOptions, ctx: &mut ConvertCtx)
        -> Result<Vec<DecodedImage>, ConversionError>;
}
pub(crate) trait Encoder: Send + Sync {
    fn format(&self) -> Format;
    fn encode(&self, images: Vec<DecodedImage>, opts: &ConversionOptions, ctx: &mut ConvertCtx,
              sink: &mut dyn OutputSink) -> Result<(), ConversionError>;
}

/// Progress reporting and cancellation passed through every stage.
pub struct ConvertCtx { /* cancel: CancelToken, progress: Box<dyn FnMut(f32) + Send>, notices */ }
impl ConvertCtx {
    pub fn check_cancelled(&self) -> Result<(), ConversionError>;   // Err(Cancelled)
    pub fn progress(&mut self, fraction: f32);
    pub fn notice(&mut self, n: NoticeKind);
}

// ---- output safety (Constitution IV) ----
/// A temp file in the destination folder that has not been committed yet. Dropping it deletes it.
pub struct StagedOutput { /* tempfile + desired base name + page */ }
impl StagedOutput {
    /// Atomic, no-clobber persist; appends " (n)" on collision. FR-018/FR-020.
    pub fn commit(self, reserved: &mut NameReservations) -> Result<OutputFile, ConversionError>;
}

// ---- jobs ----
pub struct JobRunner { /* registry, semaphore(available_parallelism) */ }
impl JobRunner {
    pub fn run(&self, job: JobSpec, cancel: CancelToken,
               events: impl Fn(JobEvent) + Send + Sync + 'static) -> JobSummary;
}
#[derive(Clone)] pub struct CancelToken(/* Arc<AtomicBool> */);
```

## Behavioral guarantees (tested in `crates/core/tests/`)

| Guarantee | Test file |
|-----------|-----------|
| The source file's bytes and mtime are unchanged after any conversion | `output_safety.rs` |
| No file remains in the destination folder after a failure or cancel | `output_safety.rs` |
| An existing file is never overwritten; the `(n)` suffix sequence is correct | `naming.rs` |
| Every one of the 57 pairs converts its reference sample into a valid output | `conversions.rs` (generated matrix) |
| Corrupt or truncated samples return `Err(Corrupt)` and never panic | `corrupt.rs` (+ `cargo fuzz` target for detection) |
| EXIF (including GPS) is kept for JPG/PNG/WebP(/AVIF) output, and orientation is reset to 1 | `metadata.rs` |
| Output dimensions match the source, except for scale/DPI/ICO options | `conversions.rs` |
| `detect_format` ignores the extension | `detect.rs` |
| SVG input never reads `http(s):` or `file:` hrefs | `svg_security.rs` |
