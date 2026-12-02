# Contract: UI ↔ Core IPC (Tauri commands and channels)

The only interface between the Svelte UI and Rust. Tauri commands are thin adapters over
`largsform-core` (Constitution III). All payloads are JSON (serde `camelCase`). Types match
[data-model.md](../data-model.md).

Permissions: the frontend may call **only** the commands below, plus `dialog:allow-open` and the
scoped `opener` permissions (research R17). There is no `fs` or `http` plugin.

## Commands

### `add_files`

Inspects paths from the file dialog or drag-and-drop. It does not decode pixels.

```ts
invoke("add_files", { paths: string[] }): Promise<AddFilesResult>

type AddFilesResult = {
  added: SourceFile[];          // newly added, in input order
  duplicates: string[];         // paths already in the list (ignored)
  rejected: { path: string; error: ConversionError }[]; // Unsupported, SourceMissing, Corrupt header
};
```

- Directories are expanded one level and non-files are ignored.
- Must return within 200 ms for 100 files (header-only reads).

### `remove_files`

```ts
invoke("remove_files", { ids: number[] }): Promise<void>
```

### `get_targets`

```ts
invoke("get_targets", { ids: number[] }): Promise<TargetsResult>

type TargetsResult = {
  targets: {
    format: OutputFormat;                 // "jpg" | "png" | "webp" | "avif" | "pdf" | "ico" | "svg"
    applicableTo: number[];               // source ids that can convert to it
    skipped: number[];                    // source ids already in this format
    options: OptionKind[];                // union across applicable sources
    notices: { kind: NoticeKind; sourceIds: number[] }[];
  }[];
};
```

The UI uses this to show the target picker, the options, and the "will be skipped" and
pre-conversion notices (US2-4, FR-016 warning, transparency notice).

### `start_job`

```ts
invoke("start_job", {
  request: {
    sourceIds: number[];        // order = PDF page order when pdfLayout = "combine"
    target: OutputFormat;
    options: {
      quality?: number;         // 1..100, default 90
      pdfDpi?: 72 | 150 | 300;  // default 150
      svgScale?: 1 | 2 | 4;     // default 1
      pdfLayout?: "combine" | "separate"; // default "combine"
      outputDir?: string | null;          // null = next to each source
    };
  },
  onEvent: Channel<JobEvent>,
}): Promise<{ jobId: number }>
```

Errors (rejected promise): `InvalidOptions`, `OutputNotWritable` (when `outputDir` is set and
can't be written to), `NothingToConvert`.

### `cancel_job` / `cancel_item`

```ts
invoke("cancel_job",  { jobId: number }): Promise<void>
invoke("cancel_item", { jobId: number, sourceId: number }): Promise<void>
```

Returns immediately. The UI receives `itemStatus: "cancelled"` within 1 s (SC-007).

### `open_output` / `reveal_output`

```ts
invoke("open_output",   { path: string }): Promise<void>
invoke("reveal_output", { path: string }): Promise<void>
```

Rejected unless `path` is an `OutputFile.path` produced in this session (an allow-list held in
Rust state).

## Channel events: `JobEvent`

```ts
type JobEvent =
  | { type: "itemStarted";  sourceId: number }
  | { type: "itemProgress"; sourceId: number; progress: number }      // 0..1, ≤ 10/s per item
  | { type: "itemFinished"; sourceId: number;
      status: "done" | "failed" | "cancelled" | "skipped";
      outputs: OutputFile[]; error?: ConversionError; notices: NoticeKind[] }
  | { type: "jobFinished";  jobId: number;
      status: "completed" | "cancelled";
      summary: { succeeded: number; failed: number; skipped: number; cancelled: number };
      combinedOutput?: OutputFile };
```

Ordering guarantees:
- `itemStarted` comes before any `itemProgress` for that item.
- Exactly one `itemFinished` is sent per item.
- `jobFinished` is always the last event for a job.

## Shared types

```ts
type OutputFormat = "jpg" | "png" | "webp" | "avif" | "pdf" | "ico" | "svg";
type InputFormat  = OutputFormat | "heic" | "tiff" | "gif";   // note: "ico" is never detected as input
type OptionKind   = "quality" | "pdfDpi" | "svgScale" | "pdfLayout";
type NoticeKind   = "transparencyFlattened" | "stylizedTrace" | "metadataDropped"
                  | "firstFrameOnly" | "firstImageOnly" | "externalSvgResourcesSkipped";

type SourceFile = {
  id: number; path: string; name: string; sizeBytes: number; format: InputFormat;
  width?: number; height?: number; pageCount?: number; frameCount?: number; hasAlpha?: boolean;
};
type OutputFile = { path: string; format: OutputFormat; sourceIds: number[]; page?: number };
type ConversionError = {
  kind: "unsupported" | "corrupt" | "tooLarge" | "protectedPdf" | "sourceMissing"
      | "outputNotWritable" | "diskFull" | "cancelled" | "internal";
  message: string;     // user-facing, plain language
  detail?: string;     // technical
};
```

## Contract tests

- Rust: `src-tauri/tests/ipc_contract.rs` serializes every type and compares it with JSON
  snapshots in `contracts/fixtures/*.json`.
- TS: `src/lib/ipc.test.ts` type-checks the same snapshots against the TS types, so drift between
  the two sides fails CI.
