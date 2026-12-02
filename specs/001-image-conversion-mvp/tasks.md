---

description: "Task list for the Image Conversion MVP"
---

# Tasks: Image Conversion MVP

**Input**: Design documents from `/specs/001-image-conversion-mvp/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md),
[data-model.md](./data-model.md), [contracts/ipc.md](./contracts/ipc.md),
[contracts/core-api.md](./contracts/core-api.md), [quickstart.md](./quickstart.md)

**Tests**: Included. Constitution V requires unit tests for converter logic, at least one fixture
test per conversion pair, and UI tests for the critical flows. Strict TDD is not required. Writing
a story's tests before its implementation is recommended.

**Organization**: Tasks are grouped by user story, so each story can be built and validated on its
own. The core library uses a decoder → normalizer → encoder pipeline (research R1). Each story
adds decoders and encoders, and the registry and 57-pair matrix test expand automatically.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependency on unfinished tasks)
- **[Story]**: US1–US4, from spec.md
- Paths follow the plan:
  - `crates/core/`: conversion library, no Tauri dependency
  - `src-tauri/`: thin Tauri shell
  - `src/`: Svelte 5 UI
  - `e2e/`: WebdriverIO

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Create the workspace, toolchain, and CI so every later task has a place to go.

- [X] T001 Create the Cargo workspace in `Cargo.toml` with members `crates/core` and `src-tauri`, `resolver = "2"`, edition 2021, a shared `[workspace.dependencies]` table (image 0.25 with features jpeg/png/tiff/gif/webp/ico/avif-native, thiserror, serde with derive, tempfile, tokio with rt-multi-thread/sync/macros), and `[profile.release]` with `lto = "thin"`, `codegen-units = 1`
- [X] T002 Create the `largsform-core` library crate in `crates/core/Cargo.toml` and `crates/core/src/lib.rs`, with empty modules `format`, `registry`, `converter`, `decode`, `encode`, `normalize`, `metadata`, `output`, `job`, `error`, matching plan.md's layout. Declare `#![forbid(unsafe_code)]` at the crate root
- [X] T003 Scaffold the Tauri 2 + Svelte 5 + TypeScript + Vite app at the repo root: `package.json` (pnpm, scripts `dev`, `build`, `tauri`, `lint`, `check`, `test`, `e2e`), `vite.config.ts`, `tsconfig.json`, `svelte.config.js`, `index.html`, `src/main.ts`, `src/App.svelte`, `src-tauri/Cargo.toml` (depends on `largsform-core` by path), `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json` (productName "Largsform", identifier `dev.largs.largsform`)
- [X] T004 [P] Add `tauri-plugin-dialog` and `tauri-plugin-opener` (Rust + JS packages) and write `src-tauri/capabilities/default.json` granting only `core:default`, `dialog:allow-open`, `opener:allow-open-path`, `opener:allow-reveal-item-in-dir`. Do not add `fs` or `http` (research R17)
- [X] T005 [P] Set a strict CSP in `src-tauri/tauri.conf.json` (`default-src 'self'; img-src 'self' asset: data: blob:; style-src 'self' 'unsafe-inline'`), disable remote URLs, and set bundle targets `dmg`, `deb`, `appimage`, `nsis`, `msi` (research R18)
- [X] T006 [P] Configure Rust linting in `rustfmt.toml` and `clippy.toml`, plus workspace lints in `Cargo.toml` (`unsafe_code = "forbid"` for core, `clippy::unwrap_used = "deny"` outside tests)
- [X] T007 [P] Configure frontend linting and testing: `eslint.config.js` (typescript-eslint + eslint-plugin-svelte), `.prettierrc`, `vitest.config.ts` (jsdom, `@testing-library/svelte`, `vitest-axe` setup in `src/test-setup.ts`)
- [X] T008 [P] Write `scripts/fetch-pdfium.sh`, which downloads a pinned bblanchon/pdfium-binaries release for macOS (arm64 + x64), Linux x64, and Windows x64 into `src-tauri/resources/pdfium/<platform>/`, verifies the SHA-256 checksums listed in the script, and exits non-zero on mismatch. Add `src-tauri/resources/pdfium/` to `.gitignore` (research R6)
- [X] T009 [P] Create the CI workflow `.github/workflows/ci.yml`:
  - Matrix: `macos-latest`, `ubuntu-22.04`, `windows-latest`
  - Steps: install the Tauri system dependencies, `pnpm install`, `scripts/fetch-pdfium.sh`, `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `pnpm lint && pnpm check && pnpm test`, and `pnpm tauri build`, uploading the installers as artifacts (Constitution II)
- [X] T010 [P] Write `README.md` covering the project purpose, prerequisites, setup/run/test commands (link to `specs/001-image-conversion-mvp/quickstart.md`), and the branching model (`feat/*` from `main`, merge to `staging`, then PR to `main`)

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: The core types, safety guarantees, and IPC plumbing that every story depends on.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete.

### Core library

- [X] T011 Implement `ConversionError` in `crates/core/src/error.rs`:
  - Kinds: `Unsupported`, `Corrupt`, `TooLarge`, `ProtectedPdf`, `SourceMissing`, `OutputNotWritable`, `DiskFull`, `Cancelled`, `Internal`
  - Each kind has a plain-language `message()` naming the file and the next step, plus an optional `detail`
  - Implement `From<std::io::Error>`: map `NotFound` to `SourceMissing`, `PermissionDenied` to `OutputNotWritable`, and `StorageFull` to `DiskFull` (FR-026)
- [X] T012 Implement `Format` in `crates/core/src/format.rs` (variants Jpeg, Png, Webp, Avif, Heic, Tiff, Gif, Svg, Pdf, Ico), with `is_input()`, `is_output()`, `extension()`, the capability flags from data-model.md (lossy, alpha, carries_exif, carries_icc), and serde serialization as lowercase strings matching `InputFormat`/`OutputFormat` in contracts/ipc.md
- [X] T013 Implement `detect_format(path)` in `crates/core/src/format.rs`, reading at most 4 KiB. Detect by:
  - Magic bytes: JPEG `FF D8 FF`, PNG signature, GIF87a/89a, TIFF `II*\0`/`MM\0*`, WebP `RIFF....WEBP`, PDF `%PDF-`
  - ISO-BMFF `ftyp` major and compatible brands: heic/heix/hevc/heim/heis/mif1/msf1 → Heic; avif/avis → Avif. Check AVIF first, because `mif1` also appears in AVIF files
  - SVG: optional UTF-8 BOM, optional `<?xml` prolog, comments, and DOCTYPE, then an `<svg` root
  - Never use the file extension (FR-002, research R13)
- [X] T014 Implement `inspect(path) -> SourceInfo` in `crates/core/src/format.rs`:
  - Uses `detect_format`, then reads header-only fields: dimensions via `image::ImageReader::into_dimensions` for raster formats, `frame_count` for GIF/WebP/TIFF, `has_alpha`
  - PDF/SVG/HEIC fields stay `None` until their decoders add header probes
  - Returns `Unsupported` for unrecognized content (FR-004)
- [X] T015 Implement `CancelToken` (`Arc<AtomicBool>`), `ConvertCtx` (`check_cancelled`, a throttled `progress` capped at 10 updates per second, `notice`), `NoticeKind`, `OptionKind`, `ConversionOptions` (defaults: quality 90, Dpi150, X1, Combine, output_dir None, with range validation), `DecodedImage`, and the `Converter`, `Decoder`, and `Encoder` traits in `crates/core/src/converter.rs`, exactly as specified in contracts/core-api.md
- [X] T016 Implement `PipelineConverter` in `crates/core/src/converter.rs`. It composes `Decoder` → `normalize::prepare(images, target)` → `Encoder`, calls `ctx.check_cancelled()` between stages, and weights progress decode 0.45 / normalize 0.1 / encode 0.45 (research R1)
- [X] T017 Implement `Registry` in `crates/core/src/registry.rs`:
  - Holds the `Vec<Box<dyn Decoder>>` and `Vec<Box<dyn Encoder>>` registered so far and builds a `PipelineConverter` for every pair where input ≠ output
  - `targets_for(format) -> Vec<Capability>` returns, per pair, the options and notices from the rules in data-model.md:
    - `quality` for JPG/WebP/AVIF output
    - `pdfDpi` for PDF input, `svgScale` for SVG input, `pdfLayout` for PDF output
    - `transparencyFlattened` for an alpha source → JPG
    - `metadataDropped` for ICO/SVG output
  - Also implement `converter(in, out)`
- [X] T018 Implement output safety in `crates/core/src/output.rs` (research R14, FR-018/FR-020):
  - `StagedOutput` wraps a `tempfile` created with prefix `.largsform-` in the destination folder, with owner-only permissions on Unix
  - `NameReservations` tracks names claimed within a job
  - `StagedOutput::commit` calls `sync_all`, then `persist_noclobber` to `<stem>.<ext>`. On `AlreadyExists`, or when the name is already reserved, it retries `<stem> (1).<ext>`, `<stem> (2).<ext>`, and so on
  - Page outputs use `<stem>-page-<n>.<ext>`
  - Dropping an uncommitted `StagedOutput` deletes its temp file
- [X] T019 Add the staging journal to `crates/core/src/output.rs` (research R14, Constitution I v1.0.1):
  - `StagingJournal::open(path)`. `StagedOutput` creation appends the staging file's absolute path (fsync), and commit or drop removes it
  - `cleanup_all()` deletes every journaled path that still exists and whose file name starts with `.largsform-`, then truncates the journal
  - The journal stores paths only
- [X] T020 Implement the EXIF utilities in `crates/core/src/metadata.rs` (research R11):
  - `reset_orientation(exif: &mut [u8])` parses the TIFF header (II/MM), walks IFD0, and overwrites tag 0x0112's value with 1 in place. It returns `Ok(false)` when the tag is absent and never panics on malformed input
  - `MetadataBundle { exif, icc, xmp }`
  - `write_metadata(path_or_bytes, format, bundle)` uses the `img-parts` crate to insert EXIF + ICC + XMP into JPEG, PNG, and WebP outputs
- [X] T021 Implement `normalize::prepare(images, target, ctx)` in `crates/core/src/normalize.rs` (FR-006, FR-007, FR-014, research R12):
  1. Apply the EXIF orientation to the pixels (`image` `apply_orientation`), then `metadata::reset_orientation`
  2. For JPG output, flatten alpha onto white
  3. Convert to 8-bit with dithering when the target is 8-bit
  4. When the target cannot embed ICC (ICO, SVG, PDF), convert the source ICC to sRGB with `qcms`; otherwise keep the pixels and carry the ICC through
  5. Set `ImageReader` `Limits` to a 2 GiB maximum allocation, which maps to `TooLarge`
- [X] T022 Implement a minimal sequential `JobRunner::run(job, cancel, events)` in `crates/core/src/job.rs`:
  - For each item, run `converter.convert` inside `std::panic::catch_unwind(AssertUnwindSafe(..))`. A panic becomes `ConversionError::Internal`, the item is Failed, and the job continues (Constitution I, research R15). Set `panic = "unwind"` in the workspace `[profile.release]`
  - Commit the staged outputs through a shared `NameReservations`
  - Check the job `CancelToken` before starting each item. Once it is set, mark the current and remaining items `Cancelled`, drop the in-flight result, and finish the job as `Cancelled`
  - Emit `JobEvent::{ItemStarted, ItemProgress, ItemFinished, JobFinished}` in the order guaranteed by contracts/ipc.md, and return `JobSummary`
  - US2 extends this with parallelism, skipping, and per-item cancel
- [X] T023 [P] Add serde `camelCase` serialization for every IPC-facing type (`SourceInfo`→`SourceFile`, `OutputFile`, `ConversionError`, `JobEvent`, `JobSummary`, `NoticeKind`, `OptionKind`, `OutputFormat`) in `crates/core/src/lib.rs` re-exports, matching contracts/ipc.md field names exactly

### Core tests (foundational guarantees)

- [X] T024 [P] Write the detection tests in `crates/core/tests/detect.rs`:
  - Every format's magic and brand cases
  - A PNG renamed to `.jpg` is detected as PNG
  - SVG with a BOM, a prolog, and leading comments
  - AVIF carrying the `mif1` brand detects as AVIF
  - Random bytes, empty files, and 3-byte files return `Unsupported`
- [X] T025 [P] Write the output safety tests in `crates/core/tests/naming.rs` and `crates/core/tests/output_safety.rs`:
  - Collision sequence `x.jpg` → `x (1).jpg` → `x (2).jpg`
  - Reservations within one batch (`a.heic` + `a.webp` → `a.jpg`, `a (1).jpg`)
  - Page naming
  - A dropped `StagedOutput` leaves no file
  - An existing file's bytes and mtime are unchanged after a colliding commit
  - The journal lists every uncommitted staging file. `cleanup_all()` removes leftovers from a simulated crash (a staging file created, then the process state discarded without drop) and never deletes a path whose name doesn't start with `.largsform-`
- [X] T026 [P] Write the EXIF patcher tests in `crates/core/tests/metadata.rs`: big- and little-endian EXIF blobs with orientations 1–8 are reset to 1 and other tags stay byte-identical. Truncated and garbage blobs return errors without panicking
- [X] T027 [P] Add cargo-fuzz targets in `crates/core/fuzz/` (`Cargo.toml` excluded from the workspace default members): `fuzz_targets/detect.rs` for `detect_format` + `reset_orientation`, and `fuzz_targets/decode.rs`, which feeds arbitrary bytes to every registered decoder and asserts the result is `Ok` or `Err`, never a panic. Seed the corpora from `tests/fixtures/samples/`. Add a nightly CI job in `.github/workflows/fuzz.yml` that runs each target for 10 minutes
- [ ] T028 Build the fixture corpus in `crates/core/tests/fixtures/samples/`, with provenance and licenses recorded in `crates/core/tests/fixtures/SOURCES.md`. Use only self-made or public-domain/CC0 files, each under 500 KB where possible:
  - JPG photos: `photo.jpg`; `gps.jpg` with camera, DateTimeOriginal, and GPS EXIF; `rotated-6.jpg` with orientation 6
  - PNG: `alpha.png`, `logo-flat.png` (flat colors), `logo-512.png` (square), `wide.png` (non-square), `png16.png` (16-bit)
  - WebP: `photo.webp` (lossy), `alpha.webp` (lossless with alpha), `animated.webp`
  - AVIF: `photo.avif`, `alpha.avif`
  - HEIC: `iphone.heic` (8-bit), `iphone-10bit-p3.heic` (grid/tiled), `android.heif`, `burst.heic` (multi-image)
  - TIFF: `photo.tiff`, `multipage.tiff`
  - GIF: `static.gif`, `animated.gif`
  - SVG: `icon.svg`, `no-size.svg` (viewBox only), `remote-href.svg` (`http` and `file:` image hrefs)
  - PDF: `1-page.pdf`, `5-pages.pdf`, `protected.pdf`
  - Misnamed: `png-named.jpg`
- [ ] T029 Write `crates/core/tests/common/mod.rs` with the test helpers:
  - `fixtures()` lists the sample paths grouped by detected format
  - `corrupt_variants(path)` writes truncated (50% and 10 bytes) and bit-flipped copies to a tempdir, so no corrupt files are committed
  - `assert_valid_output(path, format)` decodes the output with an independent path: `image` for raster formats, `pdfium` page count for PDF, `usvg` parse for SVG, `image` ICO decode

### Tauri shell & UI plumbing

- [X] T030 Implement app state and setup in `src-tauri/src/state.rs` and `src-tauri/src/lib.rs`:
  - `AppState { registry: Arc<Registry>, sources: Mutex<HashMap<SourceId, SourceInfo>>, jobs: Mutex<HashMap<JobId, CancelToken>>, outputs_allow_list: Mutex<HashSet<PathBuf>>, next ids }`
  - Register the dialog and opener plugins and the commands from contracts/ipc.md
  - Open the `StagingJournal` at `app.path().app_data_dir()/staging-journal.txt` and run `cleanup_all()` at startup, before the first job is accepted
  - On `RunEvent::ExitRequested`, cancel every job, wait up to 2 s for workers, then call `cleanup_all()` again
- [X] T031 Implement the `add_files`, `remove_files`, and `get_targets` commands in `src-tauri/src/commands.rs`:
  - `add_files` canonicalizes paths, expands directories one level, de-duplicates against state, calls `core::inspect`, and returns `{added, duplicates, rejected}`
  - `get_targets` aggregates `targets_for` across the selected sources into `applicableTo`, `skipped`, `options`, and `notices`, per contracts/ipc.md
- [X] T032 Implement the `start_job` command in `src-tauri/src/commands.rs`:
  - Validates the options and that `outputDir` is writable (fail fast with `OutputNotWritable` or `InvalidOptions`)
  - Spawns `JobRunner::run` in `tokio::task::spawn_blocking` and forwards `JobEvent`s to the `Channel<JobEvent>`
  - Adds every committed output path to `outputs_allow_list`
- [X] T033 Implement the `open_output`, `reveal_output`, and `cancel_job` commands in `src-tauri/src/commands.rs`:
  - `open_output` and `reveal_output` reject paths that are not in `outputs_allow_list`, then call `tauri_plugin_opener`'s `open_path` and `reveal_item_in_dir`
  - `cancel_job` sets the job's `CancelToken` in `AppState.jobs` and returns immediately. The job's token is removed on `JobFinished`
- [X] T034 [P] Write the IPC contract snapshot test in `src-tauri/tests/ipc_contract.rs`. It serializes a sample of each IPC type and compares it with `specs/001-image-conversion-mvp/contracts/fixtures/*.json`; create those fixture JSON files in this task
- [X] T035 [P] Write the typed IPC client in `src/lib/ipc.ts` and type it against the same snapshots in `src/lib/ipc.test.ts`:
  - The TS types from contracts/ipc.md
  - Wrappers `addFiles`, `removeFiles`, `getTargets`, `startJob` (creates a `Channel<JobEvent>` and passes an `onEvent` callback), `cancelJob`, `cancelItem`, `openOutput`, `revealOutput`
- [X] T036 [P] Implement the UI state store in `src/lib/state.svelte.ts` using Svelte 5 runes: the file list (ordered, reorderable), the selected target, options with defaults, per-item status, progress, outputs, and errors, the job status and summary, and an `announce(message)` queue
- [X] T037 [P] Implement the accessible app shell in `src/App.svelte` and `src/lib/components/LiveAnnouncer.svelte`:
  - Landmarks (`header`, `main`) and a skip link
  - A polite `aria-live` region fed by `announce()`
  - Visible `:focus-visible` styles
  - Light and dark themes via `prefers-color-scheme`
  - Animations disabled under `prefers-reduced-motion`
  - Color tokens in `src/app.css` meeting 4.5:1 contrast (Constitution VII)

**Checkpoint**: The workspace builds on all three OSes in CI. Detection, safety, and metadata
tests pass. The app opens an empty, accessible window. The registry is empty until the stories
add decoders and encoders.

---

## Phase 3: User Story 1 — Convert a single image to another format (Priority: P1) 🎯 MVP

**Goal**: The user adds one image and picks JPG, PNG, WebP, or AVIF. They get a correct, upright,
metadata-preserving output next to the source. The 7 raster inputs (JPG, PNG, WebP, AVIF, TIFF,
GIF, HEIC) × 4 raster outputs give 24 pairs.

**Independent Test**: Run `cargo test -p largsform-core --test conversions` (all 24 raster pairs
pass) and quickstart scenarios 1–5, 15, and 16 on each OS.

### Research spikes (run first)

- [ ] T038 [US1] Run the HEIC decoder spike (research R5) in `crates/core/examples/heic_spike.rs`:
  - Decode every HEIC/HEIF fixture with the `heic` crate and compare it with reference PNGs (PSNR ≥ 40 dB; generate the references once with `heif-convert` and commit them to `crates/core/tests/fixtures/reference/`)
  - Extract the EXIF and ICC
  - Time a 12 MP decode (< 1 s in release)
  - Record pass or fail and the chosen backend in `specs/001-image-conversion-mvp/research.md` under R5. On failure, switch to `libheif-rs` with `embedded-libheif` plus a vendored libde265, and note the LGPL linking approach
- [ ] T039 [P] [US1] Run the AVIF encode benchmark (research R4, Q4) in `crates/core/examples/avif_bench.rs`: time `ravif` at speeds 6, 8, and 10 on a 12 MP JPG in a release build, and check whether `ravif` can embed EXIF (Q3). Record the numbers, the chosen speed (the slowest that meets the SC-002 AVIF budget of < 3 s), and the EXIF approach in `specs/001-image-conversion-mvp/research.md` R4/Q3. If no speed meets 3 s, stop and evaluate `libavif` + SVT-AV1 per plan.md Complexity Tracking

### Tests for User Story 1

- [ ] T040 [P] [US1] Write the generated conversion matrix in `crates/core/tests/conversions.rs`:
  - For every pair in `Registry::new()`, convert each sample of that input format into a tempdir
  - Assert `assert_valid_output`, the expected dimensions (equal to the source, after orientation), and that the source bytes and mtime are unchanged
  - Print `N/N pairs OK`, so the matrix grows automatically as later stories register more decoders and encoders
- [ ] T041 [P] [US1] Write the corrupt-input tests in `crates/core/tests/corrupt.rs`: every `corrupt_variants` of every sample, converted to every registered target, returns `Err(Corrupt | Unsupported)`, never panics (`catch_unwind` guard), and leaves no file in the output dir
- [ ] T042 [P] [US1] Extend `crates/core/tests/metadata.rs` with end-to-end checks:
  - `gps.jpg` → PNG, WebP, and JPG keeps Make, Model, DateTimeOriginal, and GPS, with Orientation = 1
  - `rotated-6.jpg` → PNG has swapped width and height
  - `iphone-10bit-p3.heic` → PNG embeds the Display P3 ICC
  - `alpha.png` → JPG has white pixels where alpha was 0

### Implementation for User Story 1

- [ ] T043 [P] [US1] Implement `RasterDecoder` in `crates/core/src/decode/raster.rs` for Jpeg, Png, Webp, Avif, Tiff, and Gif using `image::ImageReader` with `Limits`:
  - Read `icc_profile()`, `exif_metadata()`, and `orientation()`, and the DPI where available
  - For animated GIF/WebP and multi-page TIFF, take the first frame/page and add the `FirstFrameOnly`/`FirstImageOnly` notice (FR-013, edge cases)
  - Map decode errors to `Corrupt`
- [ ] T044 [P] [US1] Implement `HeicDecoder` in `crates/core/src/decode/heic.rs` with the backend chosen in T038: decode the primary image (grid tiles assembled), take the EXIF and ICC from the HEIF metadata items, and add a `FirstImageOnly` notice when there are multiple top-level images. Add HEIC dimensions to `inspect` in `crates/core/src/format.rs`
- [ ] T045 [P] [US1] Implement `JpegEncoder` and `PngEncoder` in `crates/core/src/encode/jpeg_png.rs`: JPEG at `opts.quality` with 4:2:0 subsampling; PNG with the default compression and 16-bit kept when the source is 16-bit. Write the output to the `StagedOutput` sink, then call `metadata::write_metadata`
- [ ] T046 [P] [US1] Implement `WebpEncoder` in `crates/core/src/encode/webp.rs` using the `webp` crate: lossy at `opts.quality` (RGBA when there is alpha), then `metadata::write_metadata` for EXIF and ICC (research R3)
- [ ] T047 [P] [US1] Implement `AvifEncoder` in `crates/core/src/encode/avif.rs` using `ravif` at the speed chosen in T039:
  - Quality mapped 1–100 → ravif quality, alpha quality equal to quality, threads from `available_parallelism`, ICC embedded
  - EXIF is required (FR-015). Use `ravif`'s EXIF support if T039 confirmed it; otherwise add `metadata::add_avif_exif(bytes, exif)` in `crates/core/src/metadata.rs`, which inserts an `Exif` item (`iinf` + `iloc` + `iref cdsc` to the primary item) into the container (research R11 step 4)
  - Report encoder progress per pass to `ctx.progress`
  - Add an AVIF case to the T042 metadata test (`gps.jpg` → AVIF keeps GPS)
- [ ] T048 [US1] Register the raster decoders (T043, T044) and encoders (T045–T047) in `Registry::new()` in `crates/core/src/registry.rs`, and confirm `targets_for(Tiff)` returns JPG, PNG, WebP, and AVIF and `targets_for(Jpeg)` excludes JPG
- [ ] T049 [P] [US1] Build the `DropZone` component in `src/lib/components/DropZone.svelte`:
  - Listens for `getCurrentWebview().onDragDropEvent` and shows a highlight on `over`
  - A visible "Add files…" button, which is the keyboard-accessible alternative (FR-001), opens `@tauri-apps/plugin-dialog` `open({ multiple: true, filters })`
  - Both paths call `addFiles`. Rejected files are announced with their message (FR-004)
- [ ] T050 [P] [US1] Build `FileList.svelte` and `FileRow.svelte` in `src/lib/components/`. Each row shows:
  - The name, detected format, dimensions, a thumbnail via `convertFileSrc` for JPG/PNG/GIF/WebP/AVIF (a format icon otherwise), and a remove button
  - A status badge with a text label, not color alone (FR-030)
  - Error text, and "Open" / "Show in folder" buttons when done (FR-021)
- [ ] T051 [P] [US1] Build `TargetPicker.svelte` in `src/lib/components/`: a radio group of the formats from `getTargets` for the current files, with arrow-key navigation and an accessible name of "Convert to"
- [ ] T052 [P] [US1] Build `OptionsPanel.svelte` and `NoticeBanner.svelte` in `src/lib/components/`:
  - A quality slider (1–100, default 90, labelled, with a numeric input), shown only when `options` includes `quality`
  - An output folder choice, "Same as source" or "Choose folder…", using the dialog `open({ directory: true })` (FR-017)
  - `NoticeBanner` lists the pre-conversion notices (e.g. transparency flattened to white) in plain language
- [ ] T053 [US1] Wire the single-file flow in `src/App.svelte`:
  - Add file → choose target → Convert button (disabled until a target is set) → `startJob`
  - While converting, the Convert button becomes a Cancel button that calls `cancelJob` and announces "Conversion cancelled" (Constitution VI: every conversion is cancellable from the first release)
  - Update the row status from the channel events and announce "Converted <name> to <FORMAT>" or the error message
  - Move focus to the result's "Open" button on success
- [ ] T054 [P] [US1] Write the UI tests in `src/lib/components/FileRow.test.ts`, `src/lib/components/TargetPicker.test.ts`, and `src/App.test.ts` with the IPC mocked:
  - Keyboard-only add → target → convert, and Cancel during a conversion
  - Statuses rendered as text
  - The error message shown
  - `axe` reports no violations on every state (empty, files added, converting, done, failed)
- [ ] T055 [US1] Write the E2E test `e2e/convert-single.spec.ts` (WebdriverIO + tauri-driver): convert `fixtures/samples/iphone.heic` to JPG through the UI and assert that `iphone.jpg` exists next to a temp copy of the source and that the source is unchanged. Add a `pnpm e2e` CI step for Ubuntu and Windows in `.github/workflows/ci.yml`

**Checkpoint**: US1 is complete. The 24 raster pairs pass on all three OSes, and the app converts
a single image end to end. This is the shippable MVP.

---

## Phase 4: User Story 2 — Convert many images at once (Priority: P2)

**Goal**: Batches with per-file status, bounded parallelism, cancellation, skipped files shown in
advance, and a summary.

**Independent Test**: Quickstart scenarios 6 and 7, plus `cargo test -p largsform-core --test job`.

### Tests for User Story 2

- [ ] T056 [P] [US2] Write the job runner tests in `crates/core/tests/job.rs`:
  - 50 mixed samples + 1 corrupt → 50 Done, 1 Failed, the others unaffected (FR-025)
  - Items already in the target format → `Skipped`, with no work done
  - Cancelling the job mid-batch: no new items start, every in-flight item ends `Cancelled` within 1 s, and the output dir has only completed outputs and no `.largsform-*` files (SC-007, FR-020)
  - `cancel_item` cancels one item only
  - Event ordering per contracts/ipc.md
  - The summary counts

### Implementation for User Story 2

- [ ] T057 [US2] Extend `JobRunner` in `crates/core/src/job.rs` with bounded parallelism (research R15):
  - A `tokio::sync::Semaphore` sized to `available_parallelism()`, plus a memory guard that admits an item only when the running total of width × height × 4 stays ≤ 50% of system RAM (via the `sysinfo` crate, refreshed once per job)
  - Items run via `spawn_blocking`
  - Commits are serialized through the shared `NameReservations`
- [ ] T058 [US2] Add skip and cancellation to `JobRunner` in `crates/core/src/job.rs`:
  - At job creation, items whose format equals the target become `Skipped`
  - A per-job `CancelToken` and per-item child tokens
  - On cancel, emit `ItemFinished { status: cancelled }` immediately, then drop the in-flight result and its `StagedOutput` when the worker returns
  - The job status moves `Running → Cancelling → Cancelled`
  - `JobSummary` counts succeeded, failed, skipped, and cancelled
- [ ] T059 [US2] Implement the `cancel_item` command in `src-tauri/src/commands.rs`, which looks up the item's child token in `AppState.jobs` and returns immediately. `cancel_job` already exists from T033
- [ ] T060 [P] [US2] Extend the `addFiles` UI to accept many files and folders: virtualize `FileList.svelte` for more than 200 rows in `src/lib/components/FileList.svelte` (keeping keyboard navigation), and add "Remove all"
- [ ] T061 [P] [US2] Show skipped files in advance in `src/lib/components/TargetPicker.svelte` and `NoticeBanner.svelte`: after a target is picked, list "N files are already <FORMAT> and will be skipped", using `getTargets().skipped` (US2 scenario 4)
- [ ] T062 [P] [US2] Build `BatchSummary.svelte` in `src/lib/components/`:
  - Overall progress (a labelled `progress` element with an `aria-valuetext` like "12 of 50 files")
  - Cancel-all and per-row cancel buttons
  - At the end, "50 converted, 1 failed, 0 skipped" with a "Show failures" filter, announced via `LiveAnnouncer` (FR-023)
- [ ] T063 [US2] Wire the batch flow in `src/App.svelte` and `src/lib/state.svelte.ts`: handle interleaved events for many items, disable editing the file list while a job runs, and re-enable it on `jobFinished`
- [ ] T064 [P] [US2] Write the UI tests in `src/lib/components/BatchSummary.test.ts`: the summary text, the cancel button calling `cancelJob`, the skipped-file notice, and an axe check
- [ ] T065 [US2] Write the E2E test `e2e/batch-failure-cancel.spec.ts`: add 20 samples + 1 truncated file → PNG and assert the summary 20/1/0; then start a batch of 50 large images, cancel it, and assert no partial files

**Checkpoint**: US1 and US2 both work. Batches are robust to failures and cancellation.

---

## Phase 5: User Story 3 — Work with PDFs (Priority: P2)

**Goal**: Images → one combined or several separate PDFs, in a user-chosen order, and PDF → one
image per page at 72, 150, or 300 DPI. On top of US1 this adds PDF in → JPG/PNG/WebP/AVIF
(4 pairs) and the 7 raster inputs → PDF (7 pairs).

**Independent Test**: Quickstart scenarios 8–10, and the PDF pairs passing in
`crates/core/tests/conversions.rs`.

### Tests for User Story 3

- [ ] T066 [P] [US3] Write the PDF tests in `crates/core/tests/pdf.rs`:
  - `5-pages.pdf` → PNG at 72, 150, and 300 DPI yields 5 files named `-page-1..5` with pixel width = page width in points × DPI ÷ 72
  - `protected.pdf` → `Err(ProtectedPdf)` with no output
  - 3 images in Combine mode → one 3-page PDF in the given order, each page's MediaBox = the image size at 72 pt/in (96 DPI fallback)
  - Separate mode → 3 PDFs
  - Combine with one corrupt input → the PDF has the 2 good pages and the corrupt item is Failed
  - Combine with all inputs failing → no PDF

### Implementation for User Story 3

- [ ] T067 [US3] Implement the PDFium loader in `crates/core/src/decode/pdf.rs`:
  - `Pdfium::bind_to_library` using the path from `LARGSFORM_PDFIUM_DIR` (set by Tauri from the resource dir) and falling back to `bind_to_system_library`
  - A one-time `pdf_available() -> bool`. The registry omits the PDF decoder when PDFium is unavailable, and `get_targets` marks it unavailable (Constitution II)
- [ ] T068 [US3] Implement `PdfDecoder` in `crates/core/src/decode/pdf.rs`:
  - Detect encryption and return `ProtectedPdf`
  - Render each page at `opts.pdf_dpi` with a white background and forms rendered
  - Call `ctx.check_cancelled()` and report progress per page
  - Return one `DecodedImage` per page with `page = Some(n)`. Add `page_count` to `inspect`
- [ ] T069 [US3] Add the PDFium resource and env wiring in `src-tauri/tauri.conf.json` (`bundle.resources` maps `resources/pdfium/<platform>/*` to `pdfium/`) and `src-tauri/src/lib.rs` (resolve `app.path().resource_dir()/pdfium` at startup and set `LARGSFORM_PDFIUM_DIR` before the registry is built)
- [ ] T070 [P] [US3] Implement `PdfEncoder` in `crates/core/src/encode/pdf.rs` using `pdf-writer` (research R7):
  - Each image becomes one page sized at 72 pt per inch from the DPI metadata (96 when absent)
  - Opaque images are embedded as DCT JPEG at quality 90; images with alpha as Flate RGB + SMask
  - The DateTimeOriginal from EXIF is set as the info `CreationDate`
  - Writes to a single `StagedOutput`
- [ ] T071 [US3] Add Combine mode to `JobRunner` in `crates/core/src/job.rs`:
  - When the target is PDF and `pdf_layout == Combine`, decode and normalize each item in list order (each item emits Done or Failed), collect the `DecodedImage`s, then call `PdfEncoder` once and commit `<first-source-stem>.pdf` as `combined_output` in `JobFinished`
  - When nothing succeeded, write no PDF
  - Separate mode uses the normal per-item path
- [ ] T072 [US3] Register `PdfDecoder` (when available) and `PdfEncoder` in `crates/core/src/registry.rs`, and add the `pdfDpi` and `pdfLayout` options
- [ ] T073 [P] [US3] Add the PDF options to `src/lib/components/OptionsPanel.svelte`: a DPI radio group (72 / 150 default / 300) shown for PDF sources, and a layout radio group ("Combine into one PDF" default / "One PDF per image") shown for PDF output
- [ ] T074 [P] [US3] Add keyboard-accessible reordering to `src/lib/components/FileList.svelte`:
  - Each row has "Move up" / "Move down" buttons with an accessible label of the file name, and mouse users can also drag to reorder
  - Announce the new position. The order is used as the page order (US3 scenario 1)
- [ ] T075 [US3] Show the PDF results in `src/lib/components/FileRow.svelte` and `BatchSummary.svelte`: multiple page outputs per row (collapsed "5 pages" with "Show in folder"), and the combined PDF as a single result with Open and Show in folder

**Checkpoint**: The PDF flows work on their own. With US1 + US3, the matrix covers 35 pairs
(24 + 4 + 7).

---

## Phase 6: User Story 4 — Icons, vectors, and modern web formats (Priority: P3)

**Goal**: SVG input (rendered safely, 1×/2×/4×), ICO output (multi-size), and SVG output (traced
vectors with a photo warning). This completes all 57 pairs.

**Independent Test**: Quickstart scenarios 11–14, and every pair in the registry passing the
matrix test. That is 43 pairs with US1 + US4, and `57/57 pairs OK` once US3 is also done.

### Tests for User Story 4

- [ ] T076 [P] [US4] Write the SVG security tests in `crates/core/tests/svg_security.rs`: rendering `remote-href.svg` performs no `http(s)` or `file:` access (assert through the resolver's call log), still produces an image, and emits the `ExternalSvgResourcesSkipped` notice. `data:` URI images render
- [ ] T077 [P] [US4] Write the ICO and SVG-output tests in `crates/core/tests/ico_svg.rs`:
  - `logo-512.png` → ICO contains exactly 16/32/48/64/128/256
  - A 40 px source → ICO contains only 16/32
  - `wide.png` → square entries with transparent padding
  - `icon.svg` → PNG at 2× has double the declared size
  - `no-size.svg` uses its viewBox size
  - `logo-flat.png` → SVG parses with `usvg`, contains `<path>` elements and no `<image>`, and re-rasterized at 1× it matches the source with PSNR ≥ 25 dB
  - `photo.jpg` is flagged `is_photographic`

### Implementation for User Story 4

- [ ] T078 [P] [US4] Implement `SvgDecoder` in `crates/core/src/decode/svg.rs` using `usvg` + `resvg` + `tiny-skia` (research R8):
  - A custom `ImageHrefResolver` accepts only `data:` URIs and records the rejected hrefs, which raise the `ExternalSvgResourcesSkipped` notice
  - Load system fonts with `fontdb` once (lazily, shared)
  - Size: the declared size × `opts.svg_scale`; the viewBox size when there is no width or height; 512×512 when there is neither
  - Transparent background. Add the SVG dimensions to `inspect`
- [ ] T079 [P] [US4] Implement `IcoEncoder` in `crates/core/src/encode/ico.rs` (research R10, FR-011): pad non-square images to a centered transparent square, then for each of 16/32/48/64/128/256 that is ≤ the source size, resize with Lanczos3 and encode as a PNG entry. Use `image::codecs::ico::IcoEncoder::write_images`
- [ ] T080 [P] [US4] Implement `SvgTraceEncoder` in `crates/core/src/encode/svg_trace.rs` using `vtracer` (research R9, FR-016): color mode, spline curves, the preset chosen by `is_photographic` (sampled unique colors > 4,096 → "photo", else "poster"), and progress reported per stage. The output never embeds raster `<image>` elements
- [ ] T081 [US4] Add the `is_photographic(image)` sampling helper in `crates/core/src/normalize.rs`, and expose a lazy `photographic` flag through `get_targets` notices (`stylizedTrace` per source) in `src-tauri/src/commands.rs`
- [ ] T082 [US4] Register `SvgDecoder`, `IcoEncoder`, and `SvgTraceEncoder` in `crates/core/src/registry.rs`, with the `svgScale` option for SVG input and the `metadataDropped` notice for ICO/SVG output. Add a unit test in `crates/core/src/registry.rs` that `Registry::new()` yields 9×7 − 6 = 57 converters when every decoder and encoder is registered (43 without PDF support)
- [ ] T083 [P] [US4] Add the SVG scale option (1× default / 2× / 4×) to `src/lib/components/OptionsPanel.svelte`, and show the `stylizedTrace` ("Photos become stylized artwork and may produce large files") and `metadataDropped` notices in `NoticeBanner.svelte` before Convert is pressed

**Checkpoint**: With US1, US3, and US4 complete, all 57 pairs are supported and pass the matrix
on all three OSes.

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Performance budgets, privacy verification, packaging, and final validation across
all stories.

- [ ] T084 [P] Write the performance budget tests in `crates/core/tests/perf.rs`, marked `#[ignore]` and run in release CI:
  - Per SC-002, for a 12 MP photo: JPG/PNG/WebP/PDF/ICO output < 1 s (including HEIC → JPG); AVIF < 3 s; SVG < 10 s for `photo.jpg` and < 2 s for `logo-flat.png`; PDF input < 1 s per page at 150 DPI
  - 100 × 12 MP JPG → JPG < 60 s
  - Cancel: `ItemFinished { cancelled }` emitted < 1 s after `cancel_job`, and no output files afterwards (SC-007)
  - Add a `cargo test --release -- --ignored perf` job (Ubuntu only) in `.github/workflows/ci.yml` (SC-002, SC-003, SC-007)
- [ ] T085 [P] Write the JPG→WebP/AVIF size check in `crates/core/tests/perf.rs`: across the photo fixtures at default quality, ≥ 90% of outputs are smaller than the source (SC-010)
- [ ] T086 [P] Write the network silence check in `e2e/offline.spec.ts`: run quickstart scenarios 1 and 14 inside a network-blocked environment (Linux CI: `unshare -n` or a firewall rule) and assert that every conversion succeeds. Also add a `cargo deny` config in `deny.toml` that bans networking crates (`reqwest`, `hyper`, `ureq`) from the dependency graph (SC-008, Constitution I)
- [ ] T087 [P] Measure the app startup and idle memory budgets with `scripts/measure-startup.sh`, which launches the release build, waits for the window, and reports the time to interactive and the RSS after 10 s idle. Record the results per OS in `specs/001-image-conversion-mvp/quickstart.md` (Constitution VI: < 2 s, < 150 MB)
- [ ] T088 [P] Write the license review in `THIRD_PARTY_LICENSES.md`: list every bundled library and binary (PDFium, libwebp, dav1d, rav1e, the HEIC backend, vtracer, resvg, image codecs), its license, and its obligations. Note the HEVC patent risk for the owner's sign-off (Constitution: Technology Constraints). Generate the Rust portion with `cargo about` (config in `about.toml`)
- [ ] T089 [P] Run an accessibility pass with a screen reader (VoiceOver on macOS, NVDA on Windows, Orca on Ubuntu) using quickstart scenario 2, and fix any issues in `src/lib/components/*.svelte`. Record the results in `specs/001-image-conversion-mvp/quickstart.md` (SC-009)
- [ ] T090 Configure signing placeholders in `src-tauri/tauri.conf.json` (macOS `signingIdentity` and notarization env vars, Windows `certificateThumbprint`), skipped when the secrets are absent, and the app icons in `src-tauri/icons/` generated with `pnpm tauri icon`
- [ ] T091 Run the full quickstart validation (all 16 scenarios) on macOS, Ubuntu, and Windows installers from CI, and record pass or fail per OS in `specs/001-image-conversion-mvp/quickstart.md` (SC-004)

---

## Dependencies & Execution Order

### Phase dependencies

- **Setup (Phase 1)**: No dependencies.
- **Foundational (Phase 2)**: Depends on Setup and **blocks all stories**. T011–T022 are mostly
  sequential (error → format → converter → registry/output/normalize → job). The test tasks
  T024–T027 and the UI plumbing T034–T037 are [P].
- **US1 (Phase 3)**: Depends on Foundational. T038 (HEIC spike) blocks T044. T039 (AVIF
  benchmark) blocks T047.
- **US2 (Phase 4)**: Depends on Foundational. It is independently testable with any registered
  decoders and encoders, but is most useful after US1.
- **US3 (Phase 5)**: Depends on Foundational. T071 (Combine mode) touches `job.rs`, so do it after
  T057–T058 if US2 is in progress at the same time.
- **Cancellation**: The basic job cancel (T022, T033, T053) ships in US1. US2 adds per-item
  cancel and parallel-safe cancellation (T058, T059).
- **US4 (Phase 6)**: Depends on Foundational. It is independent of US2 and US3.
- **Polish (Phase 7)**: After the desired stories. T084/T085 need US1 encoders. T091 needs all
  stories.

### Story dependency graph

```text
Setup ─▶ Foundational ─┬─▶ US1 (P1, MVP) ─┐
                       ├─▶ US2 (P2) ──────┤
                       ├─▶ US3 (P2) ──────┼─▶ Polish
                       └─▶ US4 (P3) ──────┘
(US3's T071 is sequenced after US2's T057–T058, because both edit crates/core/src/job.rs)
```

### Within each story

Spikes → tests → decoders/encoders [P] → registry registration → Tauri command changes →
UI components [P] → App wiring → E2E.

---

## Parallel Examples

### User Story 1

```bash
# After T038/T039 spikes, codecs in parallel (separate files):
Task: "T043 RasterDecoder in crates/core/src/decode/raster.rs"
Task: "T044 HeicDecoder in crates/core/src/decode/heic.rs"
Task: "T045 Jpeg/Png encoders in crates/core/src/encode/jpeg_png.rs"
Task: "T046 WebpEncoder in crates/core/src/encode/webp.rs"
Task: "T047 AvifEncoder in crates/core/src/encode/avif.rs"
# UI components in parallel:
Task: "T049 DropZone.svelte"  Task: "T050 FileList/FileRow.svelte"
Task: "T051 TargetPicker.svelte"  Task: "T052 OptionsPanel/NoticeBanner.svelte"
```

### User Story 2

```bash
Task: "T060 FileList virtualization"  Task: "T061 skipped-files notice"  Task: "T062 BatchSummary.svelte"
```

### User Story 3

```bash
Task: "T070 PdfEncoder in crates/core/src/encode/pdf.rs"   # while T067/T068 build the decoder
Task: "T073 PDF options in OptionsPanel.svelte"  Task: "T074 reorder in FileList.svelte"
```

### User Story 4

```bash
Task: "T078 SvgDecoder"  Task: "T079 IcoEncoder"  Task: "T080 SvgTraceEncoder"  Task: "T083 UI options/notices"
```

---

## Implementation Strategy

### MVP first (User Story 1 only)

1. Phase 1 Setup → Phase 2 Foundational (CI green on 3 OSes).
2. Phase 3 US1, starting with the HEIC spike and the AVIF benchmark.
3. **Stop and validate**: the 24-pair matrix passes, quickstart scenarios 1–5, 15, and 16 pass on
   each OS, and the installers build.
4. Merge `feat/001-image-conversion-mvp` → `staging` for testing, then PR to `main`.

### Incremental delivery

1. US1: everyday photo conversions (HEIC/WebP/AVIF/TIFF/GIF → JPG/PNG/WebP/AVIF).
2. US2: batches, cancellation, summary.
3. US3: image ↔ PDF.
4. US4: SVG in, ICO out, SVG out. All 57 pairs.
5. Polish: performance, privacy, licenses, signing, cross-OS validation.

Each increment keeps the earlier stories' matrix tests green.

---

## Notes

- [P] means different files and no dependency on unfinished tasks.
- Never weaken a guarantee test (output safety, metadata, corrupt input) to make code pass. Fix
  the code instead (Constitution IV and V).
- Commit after each task or logical group with Conventional Commits (`feat(core): …`,
  `test(core): …`, `feat(ui): …`, `ci: …`), with no co-author trailers.
- Record spike outcomes (T038, T039) in research.md before building on them.
