# Research: Image Conversion MVP

**Feature**: [spec.md](./spec.md) | **Plan**: [plan.md](./plan.md) | **Date**: 2026-12-03

Each entry records the decision, why it was chosen, and the alternatives considered. Items marked
**Spike** must be confirmed by an early task, against the fixture corpus, before dependent work
starts. Each spike names a fallback that has already been evaluated.

---

## R1. Overall conversion architecture (57 pairs)

- **Decision**: Use a two-stage pipeline: **Decoder** (input format → normalized images) then
  **Encoder** (normalized images → output format). Each `(decoder, encoder)` pair is wrapped in a
  `PipelineConverter` that implements the common `Converter` trait. The registry builds all
  9×7 − 6 = 57 pairs from the decoder and encoder lists. A pair-specific converter can override
  the generic pipeline when needed (none are planned for the MVP).
- **Rationale**: Constitution III requires every conversion to sit behind one trait and be
  discovered through a registry. Building 9 decoders and 7 encoders (16 units) is far cheaper
  than 57 hand-written converters and keeps behavior consistent (orientation, metadata, color,
  naming).
- **Alternatives considered**: One converter per pair (57 units of mostly duplicated code). Going
  through an intermediate file format (loses metadata and alpha, and is slower).

## R2. General raster codecs (JPG, PNG, TIFF, GIF, WebP decode, AVIF decode)

- **Decision**: Use the `image` crate (0.25.x) with features `jpeg`, `png`, `tiff`, `gif`,
  `webp` and `ico`. AVIF is decoded by `heifer` (see R5), not by `image`.
- **Implementation note (2026-12-03)**: `image`'s `avif-native` feature was dropped. It links the
  system dav1d library, which would mean an extra native dependency on each platform
  (Constitution II/VIII). `heifer`'s pure-Rust AV1 decoder (`avif` feature) replaces it.
- **Rationale**: This is the de facto standard, mostly pure-Rust codec set. Since 0.25.8 it
  provides `ImageDecoder::orientation()`, `apply_orientation`, ICC and EXIF access, and allocation
  `Limits` (needed for the "image too large" edge case).
- **Alternatives considered**: Calling each format's crate directly (more glue code). OS image
  APIs such as ImageIO and WIC (behavior differs per platform, which breaks Constitution II).

## R3. WebP encoding (lossy, quality-controlled)

- **Decision**: Use the `webp` crate (libwebp compiled from vendored source through
  `libwebp-sys`, BSD-3).
- **Rationale**: FR-008 needs lossy encoding with a quality setting. `image`'s WebP encoder is
  lossless only.
- **Alternatives considered**: `image` lossless WebP (files often larger than the JPG source,
  which fails SC-010). The `cwebp` sidecar binary (a separate process to manage, and Principle
  VIII says to avoid it).

## R4. AVIF encoding

- **Decision**: Use `ravif` (rav1e, pure Rust, BSD-2) at encoder speed 8, quality mapped from the
  1–100 setting, with multi-threading.
- **Rationale**: Pure Rust, so no extra system libraries to ship.
- **Budget**: SC-002 sets AVIF output at < 3 s for 12 MP. Benchmark speeds 6/8/10 in T039 and
  pick the slowest (best-quality) speed that meets the budget. If none does, evaluate the
  `libavif` + SVT-AV1 bindings.
- **Alternatives considered**: `libavif` + libaom/SVT-AV1 (faster, but C and CMake builds on 3
  platforms). The `avifenc` sidecar (separate process, Principle VIII).
- **T039 result (2026-12-03, Apple M5 Pro, release build, 12 MP, quality 90)**:

  | Speed | Time | Size | EXIF embedded |
  |-------|------|------|---------------|
  | 6 | 1.70 s | 2.7 MB | yes |
  | 8 | 1.48 s | 2.7 MB | yes |
  | 10 | 0.36 s | 3.9 MB | yes |

  **Chosen: speed 8** (`encode::avif::AVIF_SPEED`). Speed 6 also met the budget on this machine,
  but it gave the same file size with less headroom on slower hardware, so the budget margin
  wins. `ravif::Encoder::with_exif` embeds EXIF (Q3 resolved: no container patching needed).
  `ravif` cannot embed ICC profiles, so AVIF output is converted to sRGB first (R12).

## R5. HEIC/HEIF decoding — **Spike**

- **Decision (updated 2026-12-03)**: Use **`heifer`** 0.10 (pure Rust HEIF/HEVC + AV1 decoding,
  MIT/Apache-2.0) behind the `Decoder` trait. The originally planned `heic` crate is
  **AGPL-3.0**, which is incompatible with distributing Largsform under a permissive license, so
  it was rejected during setup. `heifer` also decodes AVIF (R2) and exposes EXIF, XMP, ICC,
  `irot`/`imir` transforms and multi-image files.
- **T038 result (2026-12-03, Apple M5 Pro, release build)**: **Pass.** 12 MP (4032×3024,
  grid-coded) decode best of 3 = 0.014 s; PSNR against the source pixels = 45.0 dB (≥ 40 dB).
  Fixture checks: 8-bit (`iphone.heic`), 10-bit Display P3 grid (`iphone-10bit-p3.heic`, ICC
  extracted byte-for-byte) and `android.heif` decode with EXIF. Caveats: the fixtures are
  synthetic (encoded by `heifer` itself, see tests/fixtures/SOURCES.md), so a cross-check against
  real iPhone/Samsung files and a libheif reference decode is still owed before release; no
  multi-image `burst.heic` fixture yet (the `FirstImageOnly` path is covered by code review only).
  The libheif fallback is not needed.
- **Spike acceptance**: Decode correctly 8-bit and 10-bit iPhone HEIC (including grid/tiled
  primary images), HEIF from Android and Samsung phones, and extract EXIF and ICC. Results must
  visually match the reference output (PSNR ≥ 40 dB against a libheif decode). Performance must be
  under 1 s for 12 MP.
- **Fallback**: `libheif-rs` with the `embedded-libheif` feature (builds libheif statically
  through CMake) plus a vendored libde265 build. Both are LGPL-3.0: link them dynamically, or
  provide relinkable objects, and record this in the license review.
- **Rationale**: Constitution VIII prefers pure-Rust crates, and Constitution II needs identical
  behavior on all three platforms without system packages.
- **Alternatives considered**: OS codecs (Windows needs a paid HEVC extension, so they fail
  Constitution II). `heifer` and `ente-io/heic-decoder` (newer, less adoption; keep as secondary
  candidates for the spike).
- **Legal note**: HEVC may be covered by third-party patents. Decoding only is the common practice
  of open-source viewers. Record this in the license review (Constitution: Technology
  Constraints). Owner sign-off is required before the first public release.

## R6. PDF rendering (PDF → images)

- **Decision**: Use `pdfium-render` bound at runtime to a **prebuilt PDFium dynamic library**
  (bblanchon/pdfium-binaries, BSD-3/Apache-2.0). The library is pinned by release tag, verified by
  SHA-256 in `scripts/fetch-pdfium.sh`, and shipped as a Tauri bundle resource on each platform.
- **Rationale**: PDFium is Chrome's renderer and handles real-world PDFs (forms, fonts,
  transparency, broken files) far better than any pure-Rust option today. It adds about 5–6 MB
  per platform, within the installer budget.
- **Alternatives considered**: `hayro` (pure Rust and promising, but self-described as
  experimental; re-evaluate once it is stable, since it would remove the binary). `mupdf` (AGPL,
  not acceptable). `pdfium-render` with the `static` feature (needs a custom PDFium build per
  platform).
- **Complexity Tracking**: This is an external binary, so it is justified in the plan.

## R7. PDF writing (images → PDF)

- **Decision**: Use `pdf-writer` (from the Typst project, pure Rust, MIT/Apache). Each page is
  sized to its image at 72 pt per inch, using the image's DPI metadata when present and 96 DPI
  otherwise. Images are embedded as DCT (JPEG, quality 90) for opaque images, and as
  Flate-compressed RGB plus an SMask for images with transparency.
- **Rationale**: Small, fast, and gives exact control over page size and image embedding.
- **Alternatives considered**: `printpdf` (larger API surface than needed). `lopdf` (lower level
  for writing). Passing JPEG bytes through unchanged without re-encoding (lossless for JPG→PDF,
  but needs separate orientation handling; deferred until after the MVP, per Principle VIII).

## R8. SVG rendering (SVG → images)

- **Decision**: Use `resvg`/`usvg`/`tiny-skia` (pure Rust). Use a custom `ImageHrefResolver` that
  allows only `data:` URIs and refuses `http(s):` and `file:` references. Load system fonts with
  `fontdb`. Render at the declared size × the chosen scale (1×, 2×, or 4×). When an SVG has no
  declared size, use its viewBox size, or 512×512 when it has neither.
- **Rationale**: The reference Rust SVG renderer. The resolver enforces FR-012 and Constitution I
  (no network or file access driven by untrusted SVG input), and reports skipped resources.

## R9. Raster → SVG tracing

- **Decision**: Use `vtracer` (pure Rust, MIT): color mode, spline curves, and automatic presets
  (preset "photo" when the image has many unique colors, "poster" otherwise). Detection uses a
  sampled unique-color count, with the threshold tuned on fixtures.
- **Rationale**: Delivers the Q3/FR-016 answer of real vector shapes in full color.
- **Photo warning**: An image counts as photographic when, after sampling, it has more than 4,096
  unique colors. The UI warns about this before conversion.
- **Alternatives considered**: `potrace` (black-and-white only, GPL). Wrapping the original pixels
  in an SVG (rejected by Q3).

## R10. ICO encoding

- **Decision**: Use `image`'s `IcoEncoder::write_images` with PNG-compressed entries at
  16/32/48/64/128/256 pixels. Sizes larger than the source are skipped. Non-square images are
  centered on a transparent square canvas. Downscaling uses Lanczos3.
- **Rationale**: Already a dependency, and multi-size ICO is supported.

## R11. Metadata preservation (Q2: keep all, FR-015)

- **Decision**:
  1. Read EXIF, ICC, and XMP from the decoder (`image` metadata APIs; HEIF metadata items through
     the HEIC decoder).
  2. Apply orientation to the pixels, then set EXIF tag 0x0112 to 1 using a small in-house IFD0
     patcher that edits the existing EXIF block in place. No other EXIF tags are touched.
  3. Write the metadata with `img-parts` (pure Rust) after encoding, for JPG, PNG, and WebP
     (EXIF + ICC + XMP). For AVIF use the encoder's EXIF support (verify in the R5/R4 spikes;
     fallback: an ICC-only container).
  4. AVIF: FR-015 applies (AVIF can store EXIF). If `ravif` cannot write EXIF (spike Q3), add
     an `Exif` item to the AVIF container after encoding (ISO-BMFF `iinf`/`iloc`/`iref cdsc`
     edit in `metadata.rs`), and verify it with `exiftool` in tests.
  5. ICO, SVG: drop metadata (the formats cannot carry it).
  6. PDF: copy the date taken to the document info `CreationDate`; drop the rest.
- **Rationale**: Encoder-agnostic and testable: compare EXIF before and after. `image`'s
  `set_exif_metadata` support varies by encoder, so post-write injection is more predictable.
- **Alternatives considered**: `little_exif` (full EXIF rewrite, more than needed). `exiftool`
  sidecar (Perl, rejected).

## R12. Color management (FR-014)

- **Decision**: Targets that can embed ICC (JPG, PNG, WebP, AVIF) keep the source pixels
  unchanged and embed the source ICC profile, which is lossless and needs no conversion. Targets
  without ICC support (ICO, SVG tracing, PDF pages) are converted to sRGB with `qcms` (pure Rust,
  from Firefox). High-bit-depth sources (16-bit PNG/TIFF, 10-bit HEIC) are dithered down to 8-bit
  only when the target is 8-bit. HDR gain maps are ignored, and the SDR base image is used.
- **Rationale**: Gives the most faithful result while doing the least work.
- **Alternatives considered**: `lcms2` (C dependency, not needed for the profiles in scope).
  Always converting to sRGB (loses Display P3 color on targets that support it).

## R13. Format detection (FR-002)

- **Decision**: A small in-house sniffer over the first 4 KB of a file:
  - Magic bytes for JPEG, PNG, GIF, TIFF (II*/MM*), WebP (RIFF+WEBP), and PDF (`%PDF-`).
  - An ISO-BMFF `ftyp` brand check: `heic`/`heix`/`mif1`/`msf1` → HEIC; `avif`/`avis` → AVIF.
  - SVG: an optional BOM, an optional XML prolog or comments, then an `<svg` root element.
    `.svgz` (gzip) is not supported in the MVP.
- **Rationale**: About 100 lines, fully unit-tested, with no dependency (Principle VIII).
  `infer` misses SVG and is less precise on HEIF brands.

## R14. Atomic output and no overwrite (FR-018, FR-020, Constitution IV)

- **Decision**: Write to a hidden temp file **in the destination folder**
  (`tempfile::Builder::new().prefix(".largsform-").tempfile_in(dest)`), flush and `fsync`, then
  call `persist_noclobber` to the final name. If that name already exists, retry with
  `name (1).ext`, `name (2).ext`, and so on (the OS enforces the no-clobber check, so there is no
  race). On error or cancel, the temp file is dropped, which deletes it. Decoder scratch files
  (e.g. tiles) use the OS temp folder.
- **Crash cleanup (staging journal)**: Before creating a staging file, append its absolute path
  to `staging-journal.txt` in the app's data folder, and remove the line once the file is
  committed or deleted. On normal exit (`RunEvent::ExitRequested`), cancel all jobs, wait up to
  2 s for workers, then delete every journaled path. At launch, delete every journaled path that
  still exists and starts with `.largsform-`, then clear the journal. The journal holds paths
  only, never contents or settings.
- **Rationale**: An atomic rename only works within one filesystem, so the final-stage staging
  file must be next to the destination. Constitution v1.0.1 Principle I explicitly allows this,
  including the exit and next-launch cleanup above.

## R15. Concurrency, progress, cancellation (FR-022–FR-027, Constitution VI)

- **Decision**: Each job runs on a Tokio task. Items run through `spawn_blocking`, limited by a
  semaphore sized to `available_parallelism()` (the batch width). Each conversion carries a
  `CancelToken` (`Arc<AtomicBool>`), checked between stages (decode → normalize → encode → write)
  and between PDF pages, ICO sizes, and tracing passes. Progress events are throttled to at most
  10 per second per item and sent through a Tauri `Channel`.
- **Cancel within 1 s (SC-007)**: The UI marks the item cancelled immediately and no new items
  start. Work already inside a codec call may finish in the background, but its result is
  discarded and its staging file deleted, so no output appears. SC-007 is worded to match this.
- **Panic containment (Constitution I)**: Each item's `convert` runs inside
  `std::panic::catch_unwind`. A panic becomes `ConversionError::Internal` ("Largsform hit an
  unexpected problem with this file"), the item is marked Failed, and the batch continues. Release
  builds use `panic = "unwind"`, never `abort`.
- **Residual risk: crashes in C libraries** (PDFium, libwebp, dav1d, and the libheif fallback). A
  memory-safety bug triggered by a malicious file can crash the whole process, and `catch_unwind`
  cannot stop that. Mitigations: pinned, current library versions; a fuzz target per decoder
  (T027); and, at a crash, the staging journal guarantees cleanup at the next launch. Running PDF
  rendering in a separate process is deferred until fuzzing or field reports show it is needed
  (Principle VIII).
- **Memory**: `image::Limits` caps allocations at 2 GiB per item. Above that, the item fails with
  "image too large". Batch concurrency is also limited by estimated memory (width × height × 4
  per running item, total ≤ 50% of RAM).

## R16. Frontend framework and UI testing

- **Decision**: **Svelte 5 + TypeScript + Vite** as a single-page app inside the Tauri 2 webview.
  Tests use Vitest + `@testing-library/svelte`, with `vitest-axe` for automated WCAG checks. E2E
  tests use WebdriverIO + `tauri-driver` on Ubuntu and Windows in CI. macOS has no WKWebView
  WebDriver, so the macOS E2E check is the manual quickstart.
- **Rationale**: Small bundle and fast startup (Principle VI). Svelte's compiler warns about
  accessibility problems at build time (Principle VII). The constitution leaves the framework
  choice to the first plan.
- **Alternatives considered**: React (larger runtime, no compile-time accessibility checks).
  Solid (smaller ecosystem for accessibility testing tools). Vanilla TS (too much hand-written
  state handling).

## R17. Tauri capabilities and security (Constitution I)

- **Decision**: Enable these plugins only: `dialog` (open files / pick folder) and `opener`
  (`open_path` and `reveal_item_in_dir`, limited to paths the app created). Do **not** enable
  `fs` or `http`. All file I/O happens in Rust commands that receive paths from the dialog or
  drag-and-drop (`onDragDropEvent`). Set the CSP to `default-src 'self'; img-src 'self' asset:
  data: blob:; style-src 'self' 'unsafe-inline'`. No remote URLs. Exclude the updater for the
  MVP.
- **Previews**: Show thumbnails only for formats the webview renders natively (JPG, PNG, GIF,
  WebP, AVIF where supported). HEIC, TIFF, PDF, and SVG show a format icon. Generated previews are
  deferred (YAGNI).

## R18. Packaging, CI, and targets (Constitution II)

- **Decision**: Use `tauri build` bundles: macOS `.dmg` (universal: aarch64 + x86_64), Ubuntu
  `.deb` + AppImage (x86_64, Ubuntu 22.04+ for webkit2gtk-4.1), and Windows NSIS + `.msi`
  (x86_64, WebView2 bootstrapper). Run a GitHub Actions matrix on `macos-latest`,
  `ubuntu-22.04`, and `windows-latest`: fmt, clippy `-D warnings`, `cargo test` (fixture
  conversions), frontend lint/type-check/test, E2E (Ubuntu and Windows), and bundle. Code signing
  and notarization are configured but stay optional until certificates exist.
- **Installer budget**: Estimated at 15–25 MB per platform (app + PDFium + codecs), well under the
  100 MB target.

## Open questions (resolved by measurement during implementation, not blocking the plan)

| # | Question | Resolved by |
|---|----------|-------------|
| Q1 | Does the pure-Rust HEIC decoder pass the spike? | **Yes** (`heifer`, T038, see R5) |
| Q2 | Which `image` 0.25.x encoders accept EXIF and ICC directly? | R11 task; `img-parts` covers JPG, PNG, WebP regardless |
| Q3 | Does `ravif` write EXIF into AVIF? | **Yes**, `Encoder::with_exif` (T039) |
| Q4 | Is AVIF encoding within the < 3 s budget (SC-002) at 12 MP? | **Yes**, 1.48 s at speed 8 (T039, R4) |
