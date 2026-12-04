# Feature Specification: Image Conversion MVP

**Feature Branch**: `feat/001-image-conversion-mvp`

**Created**: 2026-12-03

**Status**: Draft

**Input**: User description: "create an initial mvp for our app. lets do the images transformations
first. 1. HEIC to JPG 2. WebP to JPG 3. WebP to PNG 4. HEIC to PNG 5. AVIF to JPG 6. AVIF to PNG
7. JPG to PDF 8. PNG to PDF 9. PDF to JPG 10. PDF to PNG 11. PNG to JPG 12. JPG to PNG
13. JPG to WebP 14. PNG to WebP 15. JPG to AVIF 16. SVG to PNG 17. PNG to ICO 18. PNG to SVG
19. TIFF to JPG 20. GIF to PNG"

## Supported Conversions (MVP scope)

**Input formats (9)**: HEIC, WebP, AVIF, JPG, PNG, TIFF, GIF, SVG, PDF
**Output formats (7)**: JPG, PNG, WebP, AVIF, PDF, ICO, SVG

Any input format can be converted to any output format except its own format (e.g., no JPG→JPG),
giving 57 conversion pairs. HEIC, TIFF and GIF are input-only in this MVP.

The 20 pairs the user listed are the **priority pairs**. They get the deepest testing (multiple
reference samples each) and define the initial experience. All other pairs are supported with at
least one reference sample each.

| #  | From | To   | #  | From | To   |
|----|------|------|----|------|------|
| 1  | HEIC | JPG  | 11 | PNG  | JPG  |
| 2  | WebP | JPG  | 12 | JPG  | PNG  |
| 3  | WebP | PNG  | 13 | JPG  | WebP |
| 4  | HEIC | PNG  | 14 | PNG  | WebP |
| 5  | AVIF | JPG  | 15 | JPG  | AVIF |
| 6  | AVIF | PNG  | 16 | SVG  | PNG  |
| 7  | JPG  | PDF  | 17 | PNG  | ICO  |
| 8  | PNG  | PDF  | 18 | PNG  | SVG  |
| 9  | PDF  | JPG  | 19 | TIFF | JPG  |
| 10 | PDF  | PNG  | 20 | GIF  | PNG  |

"JPG" includes files with the `.jpg` and `.jpeg` extensions; "TIFF" includes `.tif` and `.tiff`;
"HEIC" includes `.heic` and `.heif`.

How non-photo inputs and outputs combine:

- **PDF or SVG input** is first rendered to an image (PDF: one image per page at the chosen DPI;
  SVG: at the chosen scale), then converted to the target. For example, PDF→WebP produces one WebP
  per page, and SVG→ICO renders the SVG and then builds the icon.
- **PDF output** accepts any image input, using the combine/separate rules in FR-009.
- **SVG output** traces the image into vector shapes (FR-016), whatever the input format.
- **ICO output** accepts any image input, using the rules in FR-011.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Convert a single image to another format (Priority: P1)

A user has one image (e.g., an iPhone HEIC photo) that an app or website won't accept. They open
Largsform, add the file by dragging it into the window or picking it with the file chooser, choose
the target format (e.g., JPG), and convert. The converted file appears next to the original, and
the original is left untouched.

**Why this priority**: This is the core value of the product. With only this story delivered, the
app is already a useful, private, offline image converter.

**Independent Test**: Add one sample file of each supported input format, convert it to each of its
offered target formats (all 57 pairs), and confirm the output opens in a standard image viewer with the expected
format and dimensions.

**Acceptance Scenarios**:

1. **Given** a valid HEIC photo, **When** the user adds it and converts to JPG, **Then** a JPG with
   the same pixel dimensions and visually equivalent content is created in the same folder, and the
   HEIC file is unchanged.
2. **Given** a file has been added, **When** the user opens the target-format choice, **Then** only
   the target formats supported for that file's actual format are offered.
3. **Given** a TIFF, **When** the user opens the target-format choice, **Then** JPG, PNG, WebP,
   AVIF, PDF, ICO and SVG are all offered, and TIFF is not.
4. **Given** a PNG with transparent areas, **When** it is converted to JPG, **Then** transparent
   areas are filled with white and the user can see that transparency is not kept in JPG.
5. **Given** a photo whose stored orientation is rotated, **When** it is converted, **Then** the
   output appears upright, the same way it looks in the system photo viewer.
6. **Given** a photo with camera, date-taken and GPS metadata, **When** it is converted to a format
   that can store metadata (e.g., JPG), **Then** the output keeps that metadata.
7. **Given** a file named `photo.png` already exists in the output folder, **When** a conversion
   would produce `photo.png`, **Then** the new file is saved as `photo (1).png` and the existing
   file is not overwritten.

---

### User Story 2 - Convert many images at once (Priority: P2)

A user has a folder of mixed images (WebP downloads, HEIC photos, AVIF files) and wants them all
as JPG. They add many files at once, pick one target format for the whole batch, and convert. They
see per-file progress, can cancel, and get a clear summary of what succeeded and what failed.

**Why this priority**: Batch conversion is the most common real-world use after single files and
saves a lot of repeated effort. It builds directly on Story 1.

**Independent Test**: Add 50 mixed-format images, convert all to PNG, and confirm 50 outputs are
created with a summary of results; then repeat while cancelling midway.

**Acceptance Scenarios**:

1. **Given** 50 images in mixed supported formats, **When** the user converts them all to JPG,
   **Then** each file shows its own status (waiting, converting, done, failed), and a summary
   reports the number of successes and failures.
2. **Given** a batch with one corrupted file, **When** the batch runs, **Then** that file is marked
   failed with a readable reason, and every other file still converts.
3. **Given** a batch in progress, **When** the user cancels, **Then** no further files start,
   the file being converted leaves no partial output, and already-finished outputs are kept.
4. **Given** a batch that includes files already in the chosen target format (e.g., JPG files
   in a batch converting to JPG), **When** the user selects the target, **Then** the app clearly
   shows which files will be skipped before conversion starts.

---

### User Story 3 - Work with PDFs (Priority: P2)

A user wants to turn scanned or photographed pages (JPG/PNG) into a single PDF to email, or to
extract the pages of a PDF as images.

**Why this priority**: Image↔PDF is a very common everyday task (forms, receipts, documents). It
has different input/output behavior than one-to-one image conversion, so it gets its own story.

**Independent Test**: Combine 3 images into one PDF and confirm it has 3 pages in the chosen order;
convert a 5-page PDF to PNG and confirm 5 numbered images are created.

**Acceptance Scenarios**:

1. **Given** 3 JPG/PNG images, **When** the user converts them to PDF with "combine into one PDF"
   (the default), **Then** one PDF is created with one page per image, in the order shown in the
   list, which the user can reorder before converting.
2. **Given** 3 images, **When** the user chooses "one PDF per image", **Then** 3 separate PDFs are
   created.
3. **Given** a 5-page PDF, **When** it is converted to PNG or JPG, **Then** 5 images named
   `<name>-page-1`, `<name>-page-2`, … are created, rendered at the default resolution of 150 DPI
   unless the user picks 72 or 300 DPI.
4. **Given** a password-protected PDF, **When** the user tries to convert it, **Then** the app
   reports that protected PDFs are not supported in this version, and no output is created.

---

### User Story 4 - Specialty outputs: icons, vectors, and modern web formats (Priority: P3)

A developer or designer needs a favicon/app icon from a PNG, a raster export of an SVG logo, an
SVG version of a PNG, or smaller WebP/AVIF files for the web.

**Why this priority**: These conversions serve a narrower audience and have format-specific
options, so they come after the general-purpose flows.

**Independent Test**: Convert a 512×512 PNG to ICO and confirm the icon has all standard sizes;
convert an SVG to PNG at 2× and confirm the doubled dimensions; convert a JPG to WebP and AVIF and
confirm both are smaller than the source at default quality.

**Acceptance Scenarios**:

1. **Given** a square PNG, **When** it is converted to ICO, **Then** a single ICO file containing
   16, 32, 48, 64, 128 and 256 pixel sizes is created. Sizes larger than the source are skipped.
2. **Given** a non-square PNG, **When** it is converted to ICO, **Then** the image is centered on a
   transparent square canvas, not stretched.
3. **Given** an SVG, **When** it is converted to PNG, **Then** it is rendered at its own declared
   size by default, with 1×, 2× and 4× scale options, and transparency is preserved.
4. **Given** a PNG logo with flat colors, **When** it is converted to SVG, **Then** the output is
   made of vector shapes that stay sharp when enlarged to 4× and closely match the source colors
   and shapes.
5. **Given** a photograph, **When** it is converted to SVG, **Then** a traced, stylized SVG is
   produced, and the user is told beforehand that photos give stylized results and large files.
6. **Given** a JPG, **When** it is converted to WebP or AVIF at default quality, **Then** the
   output is visually equivalent to the source.
7. **Given** an animated GIF, **When** it is converted to PNG, **Then** the first frame is
   exported, and the user is told that only the first frame was used.

---

### Edge Cases

- **Wrong extension**: A file named `.jpg` that is actually a PNG is detected by its contents and
  treated as a PNG. A file whose contents match no supported format is rejected with
  "Unsupported or unrecognized file".
- **Corrupt or truncated files**: Conversion fails for that file with a readable error. The app
  does not crash, freeze, or leave partial output behind.
- **Very large images** (e.g., 100+ megapixel TIFF or panorama): The conversion completes or fails
  with a clear "image too large" message. The app stays responsive throughout.
- **Multi-page TIFF or multi-image HEIC** (bursts, Live Photo stills): The first/primary image is
  converted, and the user is told that the other images were not converted.
- **SVG referencing external resources** (remote images or fonts): External resources are not
  fetched, because the app works offline and must not contact the network. The image is rendered
  without them, and the user is told that external content was skipped.
- **Wide-color or HDR images** (e.g., HEIC from recent phones): Colors are converted to standard
  color for formats that cannot store wide color, with no visible color shifts or banding.
- **Output folder not writable or disk full**: That file fails with a clear message naming the
  folder. Any partial output is removed.
- **Same file added twice**: It is listed once.
- **File moved or deleted after being added but before conversion**: That file fails with
  "File no longer available".
- **Conversion cancelled or app closed mid-conversion**: No partial output files remain, and all
  temporary files are cleaned up.
- **Output name collisions within one batch** (e.g., `a.heic` and `a.webp` both → `a.jpg`):
  Each output gets a unique name (`a.jpg`, `a (1).jpg`).

## Requirements *(mandatory)*

### Functional Requirements

**Input & format detection**

- **FR-001**: Users MUST be able to add files by dragging them onto the app window and by using a
  file chooser. The file chooser MUST be fully usable with the keyboard alone.
- **FR-002**: The app MUST identify each file's format from its contents, not only its extension.
- **FR-003**: The app MUST support converting every input format to every output format except
  its own (57 pairs, see "Supported Conversions"). For each added file, it MUST offer all output
  formats except the file's own detected format.
- **FR-004**: The app MUST reject unsupported or unrecognized files with a message naming the file.

**Conversion behavior**

- **FR-005**: Converted images MUST keep the source pixel dimensions unless the user chooses a
  scale or resolution option (SVG scale, PDF resolution, ICO sizes).
- **FR-006**: When converting to a format without transparency (JPG), transparent areas MUST be
  filled with white.
- **FR-007**: Outputs MUST appear in the correct orientation (stored rotation applied).
- **FR-008**: For lossy outputs (JPG, WebP, AVIF), the app MUST use a default quality of 90 (on a
  1–100 scale) that the user can change before converting.
- **FR-009**: Image→PDF MUST default to combining all selected images into one PDF, in a
  user-reorderable order, with an option to make one PDF per image. Each page MUST be sized to its
  image.
- **FR-010**: PDF→image MUST export every page as a separate, page-numbered image, at 150 DPI by
  default, with 72 and 300 DPI options.
- **FR-011**: PNG→ICO MUST produce one ICO file containing the 16, 32, 48, 64, 128 and 256 pixel
  sizes, skipping sizes larger than the source. Non-square images are centered on a transparent
  canvas.
- **FR-012**: SVG→PNG MUST render at the SVG's declared size by default, with 1×, 2× and 4× options,
  keeping transparency. External resources referenced by the SVG MUST NOT be fetched.
- **FR-013**: GIF→PNG MUST export the first frame. When the GIF is animated, the user MUST be told
  that only the first frame was used.
- **FR-014**: Wide-color images MUST be converted to standard color when the target cannot store
  wide color, with no visible color shift.
- **FR-015**: Converted images MUST keep all source metadata (camera info, date taken, GPS
  location, color profile) when the target format can store it. The stored orientation MUST be
  reset to "upright" after rotation is applied (FR-007), so the output is not rotated twice.
  Metadata MUST be dropped only when the target format cannot store it (e.g., ICO, SVG).
- **FR-016**: Conversion to SVG MUST trace the image into full-color vector shapes, with the level
  of detail chosen automatically. The output MUST NOT simply embed the original pixels. Before
  converting a photographic image to SVG, the user MUST be told that results will be stylized and
  the files may be large.

**Output & safety**

- **FR-017**: Outputs MUST be saved in the source file's folder by default. The user MUST be able
  to choose a different output folder for the current conversion.
- **FR-018**: Output files MUST keep the source file's base name with the new extension. If that
  name already exists, a numbered suffix (`name (1).ext`, `name (2).ext`, …) MUST be used. Existing
  files MUST never be overwritten.
- **FR-019**: Source files MUST never be modified, moved, or deleted.
- **FR-020**: A failed or cancelled conversion MUST NOT leave partial or empty output files.
- **FR-021**: After conversion, users MUST be able to open the output file or reveal it in the
  system file manager.

**Batch, progress & errors**

- **FR-022**: Users MUST be able to convert multiple files in one operation to one chosen target
  format.
- **FR-023**: Each file MUST show its status (waiting, converting, done, failed, skipped). A batch
  summary MUST report the number of files that succeeded, failed, or were skipped.
- **FR-024**: Users MUST be able to cancel a single conversion or a whole batch at any time.
- **FR-025**: One file's failure MUST NOT stop the rest of the batch.
- **FR-026**: Error messages MUST say which file failed, why in plain language, and what the user
  can do. Technical details MAY be available on request.
- **FR-027**: The app MUST stay responsive (scrolling, clicking, cancelling) during conversion.

**Privacy, platform & accessibility**

- **FR-028**: All conversions MUST happen on the user's device and MUST work with no internet
  connection. No file contents, names, or paths may be sent anywhere.
- **FR-029**: All conversions in this spec MUST be available on macOS, Ubuntu, and Windows. If a
  conversion cannot be supported on one platform, the app MUST show it as unavailable there rather
  than fail.
- **FR-030**: Every action MUST be operable by keyboard alone. Progress, completion, and errors
  MUST be announced to screen readers. Status MUST NOT be conveyed by color alone.
- **FR-031**: Temporary files created during conversion MUST be removed when the conversion
  finishes, fails, or is cancelled.

### Key Entities

- **Source File**: A file the user added. Attributes: location, name, detected format, size,
  pixel dimensions (or page count for PDFs), frame/page count where relevant.
- **Conversion Job**: One request to convert one or more source files to a target format.
  Attributes: target format, options (quality, PDF resolution, SVG scale, combine/separate PDF),
  output folder, overall status, summary counts.
- **Conversion Item**: One source file within a job. Attributes: source file, status (waiting,
  converting, done, failed, skipped, cancelled), progress, resulting output file(s), error reason.
- **Output File**: A file the app produced. Attributes: location, final name (after collision
  handling), format, related source file(s), page number when exported from a PDF.
- **Format Capability**: Which target formats each input format can convert to, and which options
  apply. This drives what the user is offered.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A first-time user can convert one image to a new format in under 30 seconds from
  opening the app, without instructions.
- **SC-002**: On a mid-range computer, a typical phone photo (12 megapixels or less) converts
  within these times, by output format:
  - JPG, PNG, WebP, PDF (single image), or ICO: under 1 second.
  - AVIF: under 3 seconds (AV1 compression is much more computationally expensive).
  - SVG: under 10 seconds for photographs (tracing a photo is inherently heavy); under 2 seconds
    for flat-color images such as logos.
  - PDF input: each page renders in under 1 second at 150 DPI.
- **SC-003**: A batch of 100 typical photos converts in under 60 seconds on a mid-range computer.
- **SC-004**: All 57 conversion pairs produce valid outputs that open correctly in each platform's
  default image or PDF viewer, verified on macOS, Ubuntu, and Windows.
- **SC-005**: For each of the 20 priority pairs (several samples each) and every other pair (at
  least one sample each), 100% of reference sample files convert successfully, and
  100% of deliberately corrupted samples produce an error message without crashing or freezing
  the app.
- **SC-006**: Zero source files are modified or overwritten across the full test suite, and zero
  partial outputs remain after failed or cancelled conversions.
- **SC-007**: Within 1 second of the user pressing Cancel, the item or batch is shown as
  cancelled, no further files start converting, and no output file is produced for anything
  cancelled. Background processing for an item already in progress may take a few seconds
  longer to wind down, but its result is discarded.
- **SC-008**: The app makes zero network requests during any conversion, as verified by monitoring
  network traffic.
- **SC-009**: Every action can be done with the keyboard alone, and an accessibility audit finds no
  WCAG 2.1 AA violations.
- **SC-010**: At default quality, JPG→WebP and JPG→AVIF outputs are smaller than the source for at
  least 90% of reference photos, with no visible quality loss at normal viewing size.

## Assumptions

- Target users are everyday consumers and creators on desktop who want quick, private conversions;
  no accounts, sign-in, or cloud features are involved.
- The app is used offline; no internet connection is required or assumed.
- MVP covers images and PDFs only. Audio, video, and document (e.g., DOCX) conversions are
  separate, later features.
- Editing features (crop, resize beyond the listed scale/DPI options, rotate, filters, compress-only)
  are out of scope for the MVP.
- Password-protected PDFs are out of scope. PDF→SVG traces the rendered page image; keeping the
  PDF's original vector content is out of scope.
- HEIC, TIFF and GIF are input-only; writing those formats is out of scope for the MVP.
- Converting a file to its own format (e.g., re-compressing a JPG) is out of scope.
- Because all processing is local, keeping metadata (including GPS) does not send any data off
  the device. Users who share converted photos are responsible for what their metadata reveals.
- Animated output (e.g., animated GIF→animated WebP) is out of scope; animated inputs use the
  first frame.
- Conversion settings are not remembered between app launches in the MVP. Defaults apply each time.
  The app may keep a small internal record of in-progress output files, used only to clean up
  leftovers after a crash. This is not a user setting and contains no file contents.
- "Mid-range computer" means a machine roughly 4 years old or newer with 8 GB of memory.
- Default quality 90, default 150 DPI, white background for transparency, and the standard ICO
  size set are industry-standard defaults and are adjustable only where stated.
