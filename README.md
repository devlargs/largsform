# Largsform

A private, offline desktop media converter for macOS, Ubuntu, and Windows, built with Rust and
[Tauri 2](https://v2.tauri.app).

All conversions run on your machine. Files are never uploaded, and the app makes no network
requests.

**Status:** in development. The first feature, image and PDF conversion, is specified in
[`specs/001-image-conversion-mvp`](specs/001-image-conversion-mvp/spec.md).

## Supported conversions (MVP)

- **Inputs:** HEIC/HEIF, WebP, AVIF, JPG, PNG, TIFF, GIF, SVG, PDF
- **Outputs:** JPG, PNG, WebP, AVIF, PDF, ICO, SVG (traced vectors)

Any input converts to any output except its own format.

## Prerequisites

| Tool          | Version                                                                      |
| ------------- | ---------------------------------------------------------------------------- |
| Rust          | stable ≥ 1.85, with `clippy` and `rustfmt`                                   |
| Node.js       | 22 LTS or newer, with pnpm                                                   |
| Platform deps | [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS |

## Setup, run, test

```bash
pnpm install
scripts/fetch-pdfium.sh          # pinned PDFium build, verified by SHA-256

pnpm tauri dev                   # run the app
pnpm tauri build                 # build installers

cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm lint && pnpm check && pnpm test
```

The full validation guide is in
[`specs/001-image-conversion-mvp/quickstart.md`](specs/001-image-conversion-mvp/quickstart.md).

## Project layout

| Path                              | Contents                                                      |
| --------------------------------- | ------------------------------------------------------------- |
| `crates/core/`                    | `largsform-core`: the conversion engine, independent of Tauri |
| `src-tauri/`                      | The Tauri shell: thin command adapters over the core          |
| `src/`                            | Svelte 5 + TypeScript UI                                      |
| `specs/`                          | Spec Kit feature specifications, plans, and tasks             |
| `.specify/memory/constitution.md` | Project principles                                            |

## Contributing

- Branches: start features from the latest `main` as `feat/NNN-short-name` (`/speckit-specify`
  does this automatically). Merge into `staging` for testing, then open a PR to `main`.
- Commits follow [Conventional Commits](https://www.conventionalcommits.org).
