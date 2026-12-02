# Quickstart & Validation: Image Conversion MVP

How to build, run, and prove the feature works end to end. See [contracts/](./contracts/) and
[data-model.md](./data-model.md) for interface details.

## Prerequisites

| Tool | Version |
|------|---------|
| Rust | stable (≥ 1.85), `rustup component add clippy rustfmt` |
| Node.js | 22 LTS + pnpm 9 |
| Tauri prerequisites | per platform: Xcode CLT (macOS); `libwebkit2gtk-4.1-dev build-essential libssl-dev libayatana-appindicator3-dev librsvg2-dev` (Ubuntu 22.04+); MSVC Build Tools + WebView2 (Windows) |
| NASM / Meson | only if the dav1d build requires them on your platform (see the `avif-native` notes) |

## Setup

```bash
pnpm install
./scripts/fetch-pdfium.sh        # downloads the pinned PDFium build and verifies its SHA-256
```

## Run

```bash
pnpm tauri dev                   # development app
pnpm tauri build                 # installers in src-tauri/target/release/bundle/
```

## Automated validation

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                     # unit + 57-pair fixture matrix + safety/metadata tests
cargo test -p largsform-core --release -- --ignored perf   # performance budget checks (SC-002/003)
pnpm lint && pnpm check && pnpm test       # ESLint, svelte-check/tsc, Vitest + axe
pnpm e2e                                   # WebdriverIO + tauri-driver (Ubuntu/Windows)
```

Expected: all pass. The fixture matrix reports `57/57 pairs OK`.

## Manual scenarios (run on macOS, Ubuntu, and Windows; SC-004)

Sample files are in `crates/core/tests/fixtures/` (`samples/` holds valid files, `corrupt/` holds
broken ones).

| # | Scenario | Steps | Expected |
|---|----------|-------|----------|
| 1 | Single HEIC → JPG (US1) | Drag `samples/iphone.heic` into the window, choose JPG, Convert | `iphone.jpg` appears next to the source, upright, with the same dimensions. The source is unchanged. Done in < 1 s |
| 2 | Keyboard only (FR-030) | Without the mouse: Tab to "Add files", pick a file, choose a target, Convert, open the output | Every step is reachable. Focus is always visible. The screen reader announces "Converted 1 file" |
| 3 | Metadata kept (FR-015) | Convert `samples/gps.jpg` → PNG, then inspect it with `exiftool` | Camera model, DateTimeOriginal and GPS are present, and Orientation = 1 |
| 4 | Transparency → JPG | `samples/alpha.png` → JPG | A notice is shown first. Transparent areas are white |
| 5 | Collision | Convert `photo.png` → JPG twice | `photo.jpg`, then `photo (1).jpg`. The first file is untouched |
| 6 | Batch + failure (US2) | Add 50 mixed samples + `corrupt/truncated.webp`, convert to PNG | 50 done, 1 failed with a readable reason. The summary shows 50/1/0 |
| 7 | Cancel (US2) | Start a batch of 100 large images, press Cancel | The UI shows cancelled within 1 s. There are no partial files and no `.largsform-*` leftovers |
| 8 | Images → one PDF (US3) | Add 3 images, reorder them, choose PDF (Combine) | One 3-page PDF in the new order, each page sized to its image |
| 9 | PDF → PNG (US3) | `samples/5-pages.pdf` → PNG at 300 DPI | `5-pages-page-1.png` … `-page-5.png`, at 300 DPI pixel size |
| 10 | Protected PDF | `samples/protected.pdf` → JPG | Fails with "Password-protected PDFs aren't supported yet". No output |
| 11 | PNG → ICO (US4) | `samples/logo-512.png` → ICO | One `.ico` containing the 16…256 sizes |
| 12 | PNG → SVG (US4) | `samples/logo-flat.png` → SVG, open it in a browser at 400% | Vector shapes, sharp when zoomed |
| 13 | Photo → SVG warning | `samples/photo.jpg` → SVG | A "stylized result / large file" notice is shown before converting |
| 14 | SVG with remote image | `samples/remote-href.svg` → PNG while monitoring the network | Renders without the remote image, shows a notice, and makes **zero** network requests (SC-008) |
| 15 | Wrong extension | `samples/png-named.jpg` → WebP | Detected as PNG and converts successfully |
| 16 | Offline | Disable networking and repeat scenario 1 | Works the same |

## Performance spot-checks (release build, mid-range machine)

| Check | Budget |
|-------|--------|
| Cold start to interactive window | < 2 s |
| Idle memory | < 150 MB |
| 12 MP photo → JPG / PNG / WebP / PDF / ICO (incl. HEIC → JPG) | < 1 s each |
| 12 MP JPG → AVIF | < 3 s |
| 12 MP photo → SVG / flat-color logo → SVG | < 10 s / < 2 s |
| PDF → image, per page at 150 DPI | < 1 s |
| 100 × 12 MP photos → JPG | < 60 s |
| Cancel → shown as cancelled, no output | < 1 s |
| Force-quit mid-conversion, relaunch | No `.largsform-*` files remain in the output folder |
