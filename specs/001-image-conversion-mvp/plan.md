# Implementation Plan: Image Conversion MVP

**Branch**: `feat/001-image-conversion-mvp` | **Date**: 2026-12-03 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/001-image-conversion-mvp/spec.md`

## Summary

Build the first version of Largsform: a Tauri 2 desktop app that converts images and PDFs fully
offline on macOS, Ubuntu, and Windows. Nine input formats (HEIC, WebP, AVIF, JPG, PNG, TIFF, GIF,
SVG, PDF) convert to seven output formats (JPG, PNG, WebP, AVIF, PDF, ICO, SVG), giving 57 pairs.
Supporting features: batch conversion, progress, cancellation, metadata preservation, and
crash-safe output.

Technical approach: a Tauri-independent Rust library (`largsform-core`) runs a
**decoder → normalizer → encoder** pipeline. Nine decoders and seven encoders combine into 57
converters behind one `Converter` trait and registry. Outputs are written atomically with no
overwrite. A Svelte 5 UI talks to the core through a small set of Tauri commands and an event
channel. See [research.md](./research.md) for every technology decision.

## Technical Context

**Language/Version**: Rust stable (≥ 1.85, edition 2021); TypeScript 5.x (frontend)

**Primary Dependencies**:
- App: Tauri 2.x, `tauri-plugin-dialog`, `tauri-plugin-opener`, Svelte 5, Vite
- Codecs:
  - `image` 0.25 (jpeg, png, tiff, gif, webp, ico, avif-native/dav1d)
  - `webp` (libwebp, lossy encode)
  - `ravif` (AVIF encode)
  - `heic` (pure-Rust HEIC; spike, with `libheif-rs` as fallback)
  - `pdfium-render` + bundled PDFium library
  - `pdf-writer`
  - `resvg`/`usvg`
  - `vtracer`
- Support: `img-parts` (EXIF/ICC/XMP write), `qcms` (color), `tempfile`, `tokio`, `thiserror`,
  `serde`

**Storage**: None. In-memory session state only. Files on disk are the user's inputs and outputs.

**Testing**:
- `cargo test`: unit tests, a generated 57-pair fixture matrix, and safety/metadata/corrupt-input
  tests
- `cargo fuzz` for format detection
- Vitest + Testing Library + `vitest-axe`
- WebdriverIO + `tauri-driver` E2E (Ubuntu/Windows)

**Target Platform**:
- macOS 11+ (universal: arm64 + x86_64), with Safari/WebKit 16+ installed (the UI bundle targets
  `safari16` because Svelte 5 emits modern JavaScript)
- Ubuntu 22.04+ x86_64 (webkit2gtk-4.1)
- Windows 10/11 x86_64 (WebView2)

**Project Type**: Desktop application (Rust core library + Tauri shell + web UI)

**Performance Goals** (Constitution VI, spec SC-002/003/007):
- Cold start < 2 s
- 12 MP single conversion: JPG/PNG/WebP/PDF/ICO output < 1 s; AVIF < 3 s; SVG < 10 s (photo)
  and < 2 s (flat color); PDF input < 1 s per page at 150 DPI
- 100 photos < 60 s
- Cancellation shown < 1 s, with no new work started and no output from cancelled items

**Constraints**:
- Fully offline, with zero network requests
- Idle memory < 150 MB
- Per-item allocation limit 2 GiB
- Installer < 100 MB (estimated 15–25 MB)
- WCAG 2.1 AA

**Scale/Scope**:
- 10 formats (9 inputs, 7 outputs), 57 pairs
- 1 main screen (file list, target picker, options, summary)
- Batches of up to about 1,000 files

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Gate | Pre-research | Post-design | Evidence |
|-----------|------|--------------|-------------|----------|
| I. Local-First Privacy & Security | No uploads or telemetry; content-based detection; no panics on bad input; least-privilege Tauri; temp cleanup (v1.0.1 staging-file exception) | ✅ | ✅ | R13 sniffer, R8 SVG href resolver, R17 (no `fs`/`http` plugins, strict CSP, opener allow-list), per-item `catch_unwind` + decoder fuzzing (R15, T022, T027), staging journal with exit and next-launch cleanup (R14, T019, T030), SC-008 network check. Residual risk of crashes in C libraries is recorded in R15 |
| II. Cross-Platform Parity | Every feature works on all 3 OSes; installers for all 3; neutral paths; platform code isolated | ✅ | ✅ | Pure-Rust codecs or vendored builds. PDFium binaries exist for all 3. CI matrix (R18). No OS codec APIs |
| III. Pluggable Converter Architecture | One `Converter` trait + registry; core independent of Tauri; external tools behind the trait | ✅ | ✅ | R1 pipeline, [core-api.md](./contracts/core-api.md). `src-tauri` commands are thin ([ipc.md](./contracts/ipc.md)). PDFium is behind the `Decoder` trait and its availability is checked at startup |
| IV. Never Destroy User Data | Sources untouched; atomic temp + rename; no silent overwrite; actionable errors | ✅ | ✅ | R14 `persist_noclobber` + `(n)` naming, `output_safety.rs`, `ConversionError.message`/`detail` |
| V. Pragmatic Testing | Unit tests for logic; ≥ 1 fixture test per pair; regression tests for bugs; UI tests for critical flows | ✅ | ✅ | 57-pair matrix (several samples for the 20 priority pairs), E2E for add → convert → error flows |
| VI. Performance & Responsiveness | Off the UI thread; progress + cancel; streaming where possible; bounded parallelism; budgets | ✅ | ✅ | R15 (spawn_blocking + semaphore + memory-aware limit, CancelToken, throttled progress). Cancel is available from US1, the first shippable increment. Per-format budgets are in SC-002 and checked by T039 and T084. Still images are decoded whole: streaming does not apply to them, and memory is bounded by `Limits` |
| VII. Accessibility (WCAG 2.1 AA) | Keyboard-only; picker alternative to drag-and-drop; screen-reader announcements; reduced motion and theme | ✅ | ✅ | R16 Svelte a11y compile checks + `vitest-axe`. A file dialog is always available. ARIA live region for job events. `prefers-reduced-motion`/`prefers-color-scheme` |
| VIII. Simplicity / YAGNI | Prefer pure Rust; justify binaries and new abstractions | ✅ | ✅ (one external binary, justified) | 16 decoders/encoders instead of 57 converters. No persistence, previews, plugin system, or updater. PDFium is the only bundled binary (Complexity Tracking) |
| Tech constraints: licensing | License review before adopting any bundled binary | ✅ | ✅ (action item) | PDFium BSD/Apache, libwebp BSD, dav1d BSD, rav1e BSD, vtracer MIT, resvg Apache/MIT. HEVC patent note and LGPL (fallback only) recorded in R5. **Owner sign-off required before the first public release** |

**Gate result**: PASS. No unjustified violations. Re-checked after constitution v1.0.1 and the
`/speckit-analyze` fixes (C1, C2, I1, I2, I3, A1, G1).

## Project Structure

### Documentation (this feature)

```text
specs/001-image-conversion-mvp/
├── plan.md              # This file
├── research.md          # Phase 0: decisions R1–R18
├── data-model.md        # Phase 1: entities, state machines, naming rules
├── quickstart.md        # Phase 1: build/run/validate guide
├── contracts/
│   ├── ipc.md           # Tauri commands + JobEvent channel (UI ↔ core)
│   └── core-api.md      # largsform-core public Rust API + guarantees
├── checklists/
│   └── requirements.md  # Spec quality checklist
└── tasks.md             # Phase 2 (/speckit-tasks, not created here)
```

### Source Code (repository root)

```text
Cargo.toml                      # workspace: crates/core, src-tauri
package.json                    # pnpm: Svelte 5 + Vite + Tauri CLI
crates/core/                    # largsform-core: no Tauri dependency
├── src/
│   ├── lib.rs
│   ├── format.rs               # Format enum + detect_format/inspect (R13)
│   ├── registry.rs             # decoders × encoders → 57 converters, targets_for
│   ├── converter.rs            # Converter trait, PipelineConverter, ConvertCtx, CancelToken
│   ├── decode/                 # mod.rs, raster.rs (image crate), heic.rs, svg.rs, pdf.rs
│   ├── encode/                 # mod.rs, jpeg_png.rs, webp.rs, avif.rs, pdf.rs, ico.rs, svg_trace.rs
│   ├── normalize.rs            # orientation, alpha flatten, color → sRGB, bit depth (R12)
│   ├── metadata.rs             # EXIF/ICC/XMP carry, orientation-tag patch (R11)
│   ├── output.rs               # StagedOutput, persist_noclobber, (n) naming (R14)
│   ├── job.rs                  # JobRunner, semaphore, events, summary (R15)
│   └── error.rs                # ConversionError kinds + user messages
├── tests/
│   ├── fixtures/{samples,corrupt}/
│   ├── conversions.rs          # generated 57-pair matrix
│   ├── detect.rs  naming.rs  output_safety.rs  metadata.rs  corrupt.rs  svg_security.rs
│   └── perf.rs                 # #[ignore] budget checks
└── fuzz/                       # cargo-fuzz target: detect_format
src-tauri/                      # Tauri shell (thin)
├── src/{main.rs, lib.rs, commands.rs, state.rs}
├── capabilities/default.json   # dialog + scoped opener only
├── tauri.conf.json             # CSP, bundle targets, resources (pdfium)
├── resources/pdfium/           # filled by scripts/fetch-pdfium.sh (not committed)
└── tests/ipc_contract.rs
src/                            # Svelte 5 UI
├── App.svelte
├── lib/
│   ├── ipc.ts                  # typed wrappers for contracts/ipc.md
│   ├── state.svelte.ts         # file list, job state (runes)
│   └── components/             # DropZone, FileList, FileRow, TargetPicker, OptionsPanel,
│                               # NoticeBanner, BatchSummary, LiveAnnouncer
└── **/*.test.ts                # Vitest + Testing Library + axe
e2e/                            # WebdriverIO specs: convert-single, batch-failure, cancel
scripts/fetch-pdfium.sh         # pinned version + SHA-256 per platform
.github/workflows/ci.yml        # macOS/Ubuntu/Windows matrix (R18)
```

**Structure Decision**: A Cargo workspace with the conversion engine in `crates/core`, kept apart
from the Tauri shell in `src-tauri` (Constitution III: core testable without the GUI). The Svelte
UI uses the standard Tauri layout at the repo root (`src/`). No separate CLI crate is built
(YAGNI): core integration tests exercise the engine directly.

## Implementation phasing (input for `/speckit-tasks`)

1. **Foundation**: Workspace, Tauri + Svelte scaffold, CI matrix, `format.rs` detection,
   `output.rs` safety, `Converter`/registry skeleton, fixtures. Run the **R5 HEIC spike** and the
   **R4 AVIF benchmark** early.
2. **US1 (P1)**: Raster decoders (JPG/PNG/WebP/AVIF/TIFF/GIF/HEIC), encoders
   (JPG/PNG/WebP/AVIF), normalize + metadata, and a single-file UI flow with accessibility.
3. **US2 (P2)**: JobRunner batch, progress channel, cancel, summary, skipped/notice UI.
4. **US3 (P2)**: PDF decoder (PDFium) and PDF encoder (combine/separate, reorder UI, DPI option).
5. **US4 (P3)**: SVG decoder (resvg + safe resolver), ICO encoder, SVG tracing encoder + photo
   warning.
6. **Polish**: Performance budget tests, network-silence check, installers for 3 OSes,
   quickstart validation on each OS.

## Complexity Tracking

| Violation / Addition | Why Needed | Simpler Alternative Rejected Because |
|----------------------|------------|--------------------------------------|
| Bundled PDFium dynamic library (external binary, Principle VIII) | FR-010 needs a reliable rendering of real-world PDFs on all 3 OSes | `hayro` (pure Rust) describes itself as experimental. `mupdf` is AGPL. OS PDF APIs differ per platform (Principle II) |
| C codec libraries compiled from vendored source (libwebp, dav1d; libheif only as fallback) | Lossy WebP encoding (FR-008/SC-010) and AVIF decoding have no production-grade pure-Rust option | Lossless-only WebP fails SC-010. The pure-Rust AV1 decoder (`rav1d`) is an option to re-evaluate later |
| Possible AVIF encoder swap — *only if `ravif` misses the < 3 s SC-002 budget in T039* | AV1 encoding is much heavier than other codecs | `libavif` + SVT-AV1 would add a C/CMake build on 3 platforms; adopt only with measured numbers |
