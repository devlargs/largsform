# Data Model: Image Conversion MVP

**Feature**: [spec.md](./spec.md) | **Plan**: [plan.md](./plan.md)

All state is in-memory for the lifetime of the app. Nothing is persisted between launches (spec
Assumptions). Rust types live in `crates/core`. Their serialized form, shared with the UI, is
defined in [contracts/ipc.md](./contracts/ipc.md).

## Format

Enumeration of every supported format and its role.

| Variant | Input | Output | Lossy quality | Alpha | Carries EXIF/ICC | Multi-image |
|---------|-------|--------|---------------|-------|------------------|-------------|
| `Jpeg`  | ✓ | ✓ | ✓ | ✗ (flatten on white) | ✓ / ✓ | ✗ |
| `Png`   | ✓ | ✓ | ✗ | ✓ | ✓ / ✓ | ✗ |
| `Webp`  | ✓ | ✓ | ✓ | ✓ | ✓ / ✓ | ✗ (animated → first frame) |
| `Avif`  | ✓ | ✓ | ✓ | ✓ | ✓* / ✓ | ✗ |
| `Heic`  | ✓ | ✗ | — | ✓ | ✓ / ✓ | primary image only |
| `Tiff`  | ✓ | ✗ | — | ✓ | ✓ / ✓ | first page only |
| `Gif`   | ✓ | ✗ | — | ✓ (1-bit) | ✗ | first frame only |
| `Svg`   | ✓ | ✓ (traced) | — | ✓ | ✗ | ✗ |
| `Pdf`   | ✓ | ✓ | (JPEG pages at 90) | ✓ (SMask) | date only | ✓ pages |
| `Ico`   | ✗ | ✓ | — | ✓ | ✗ | ✓ sizes |

\* Subject to research spike Q3.

**Validation**: A format is assigned only by content sniffing (research R13). The file extension
is used only for naming outputs.

## SourceFile

A file the user added.

| Field | Type | Notes |
|-------|------|-------|
| `id` | `SourceId` (u64) | Unique within the session |
| `path` | absolute path | Canonicalized and used for de-duplication (edge case: same file added twice) |
| `name` | string | File name for display |
| `size_bytes` | u64 | |
| `format` | `Format` | Detected from content |
| `dimensions` | `{width, height}?` | From the header only, without a full decode. Unknown for PDFs |
| `page_count` | u32? | PDF only |
| `frame_count` | u32? | GIF/WebP/TIFF/HEIC; > 1 triggers the "first frame/page only" notice |
| `has_alpha` | bool? | Drives the transparency → white notice for JPG |
| `is_photographic` | bool? | Computed lazily when SVG is the target (research R9) |
| `warnings` | `Warning[]` | e.g. `AnimatedFirstFrameOnly`, `MultiImageFirstOnly` |

**Rules**: The path must exist and be readable when added. A format that cannot be detected
rejects the file (FR-004) and it does not enter the list.

## Target / FormatCapability

The registry's view of what is possible.

| Field | Type | Notes |
|-------|------|-------|
| `input` | `Format` | |
| `output` | `Format` | `input != output` |
| `options` | `OptionKind[]` | Which options apply: `Quality` (JPG/WebP/AVIF out), `PdfDpi` (PDF in), `SvgScale` (SVG in), `PdfLayout` (PDF out) |
| `notices` | `NoticeKind[]` | e.g. `TransparencyFlattened` (alpha → JPG), `StylizedTrace` (photo → SVG), `MetadataDropped` (→ ICO/SVG) |

57 entries are built by the registry. `targets_for(format)` returns all outputs except the
format itself (FR-003).

## ConversionOptions

| Field | Type | Default | Valid range |
|-------|------|---------|-------------|
| `quality` | u8 | 90 | 1–100 |
| `pdf_dpi` | enum | `Dpi150` | `Dpi72`, `Dpi150`, `Dpi300` |
| `svg_scale` | enum | `X1` | `X1`, `X2`, `X4` |
| `pdf_layout` | enum | `Combine` | `Combine`, `Separate` |
| `output_dir` | path? | `None` → each source's own folder | Must exist and be writable (checked at job start) |

Options that do not apply to a pair are ignored.

## ConversionJob

One "Convert" action.

| Field | Type | Notes |
|-------|------|-------|
| `id` | `JobId` (u64) | |
| `target` | `Format` | One target for the whole job (FR-022) |
| `options` | `ConversionOptions` | |
| `items` | `ConversionItem[]` | In the user's list order. For `Combine`, this order is the page order |
| `status` | `JobStatus` | See the state machine below |
| `summary` | `{succeeded, failed, skipped, cancelled}` | Filled in once the job is finished |
| `combined_output` | `OutputFile?` | Only for PDF output with `Combine` |

**Skipped items**: Items whose format equals the target are marked `Skipped` before the job
starts, and the UI shows them beforehand (US2 scenario 4).

## ConversionItem

| Field | Type | Notes |
|-------|------|-------|
| `source` | `SourceId` | |
| `status` | `ItemStatus` | |
| `progress` | f32 0..1 | Per-stage weighted estimate |
| `outputs` | `OutputFile[]` | One file normally. One per page for PDF→image |
| `error` | `ConversionError?` | When `Failed` |
| `notices` | `NoticeKind[]` | Notices that applied, e.g. `ExternalSvgResourcesSkipped` |

### Item state machine

```text
Waiting ──start──▶ Converting ──ok──▶ Done
   │                  │ └──error──▶ Failed
   │                  └──cancel──▶ Cancelled   (temp output deleted)
   ├──cancel──▶ Cancelled
   └──(format == target, at job creation)──▶ Skipped
```

In `Combine` mode each item goes `Converting → Done` once it is decoded and staged. The combined
PDF is written after the last item. If no item succeeded, no PDF is written and the job reports a
failure.

### Job state machine

```text
Pending ──run──▶ Running ──all items terminal──▶ Completed
                    └──cancel job──▶ Cancelling ──in-flight items end──▶ Cancelled
```

`Completed` holds even when some items failed. The summary shows the counts (FR-023, FR-025).

## OutputFile

| Field | Type | Notes |
|-------|------|-------|
| `path` | absolute path | Final name after collision handling (`name (n).ext`) |
| `format` | `Format` | |
| `source` | `SourceId[]` | Several for a combined PDF |
| `page` | u32? | Set when exported from a PDF page (`<name>-page-<n>`) |

**Naming rules (FR-018)**:
- Single output: `<stem>.<ext>`, where ext is `jpg`, `png`, `webp`, `avif`, `pdf`, `ico`, or `svg`.
- PDF page: `<stem>-page-<n>.<ext>` (1-based, not zero-padded).
- Combined PDF: `<first-source-stem>.pdf`.
- On collision: `<base> (1).<ext>`, `<base> (2).<ext>`, … Names reserved by other outputs in the
  same batch count as collisions too.

## ConversionError

| Field | Type | Notes |
|-------|------|-------|
| `kind` | enum | `Unsupported`, `Corrupt`, `TooLarge`, `ProtectedPdf`, `SourceMissing`, `OutputNotWritable`, `DiskFull`, `Cancelled`, `Internal` |
| `message` | string | Plain language: what failed and what the user can do (FR-026) |
| `detail` | string? | Technical detail, shown on request |

## Decoded intermediate (internal, not exposed over IPC)

`DecodedImage { pixels: DynamicImage, icc: Option<Vec<u8>>, exif: Option<Vec<u8>>, xmp: Option<Vec<u8>>, page: Option<u32>, dpi: Option<(f32, f32)> }`

Decoders return `Vec<DecodedImage>`: one entry, or one per PDF page. The normalizer applies
orientation, patches EXIF orientation, and converts color when the target needs it. Encoders then
consume the result. See [contracts/core-api.md](./contracts/core-api.md).
