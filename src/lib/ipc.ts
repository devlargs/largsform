// Typed client for the Rust core (specs/001-image-conversion-mvp/contracts/ipc.md).
import { Channel, invoke } from "@tauri-apps/api/core";

export const OUTPUT_FORMATS = ["jpg", "png", "webp", "avif", "pdf", "ico", "svg"] as const;
export const FORMATS = [
  "jpg",
  "png",
  "webp",
  "avif",
  "heic",
  "tiff",
  "gif",
  "svg",
  "pdf",
  "ico",
] as const;
export const OPTION_KINDS = ["quality", "pdfDpi", "svgScale", "pdfLayout"] as const;
export const NOTICE_KINDS = [
  "transparencyFlattened",
  "stylizedTrace",
  "metadataDropped",
  "firstFrameOnly",
  "firstImageOnly",
  "externalSvgResourcesSkipped",
] as const;
export const ERROR_KINDS = [
  "unsupported",
  "corrupt",
  "tooLarge",
  "protectedPdf",
  "sourceMissing",
  "outputNotWritable",
  "diskFull",
  "cancelled",
  "internal",
] as const;

export type OutputFormat = (typeof OUTPUT_FORMATS)[number];
export type Format = (typeof FORMATS)[number];
export type InputFormat = Exclude<Format, "ico">;
export type OptionKind = (typeof OPTION_KINDS)[number];
export type NoticeKind = (typeof NOTICE_KINDS)[number];
export type ErrorKind = (typeof ERROR_KINDS)[number];

export interface ConversionError {
  kind: ErrorKind;
  message: string;
  detail?: string;
}

export interface SourceFile {
  id: number;
  path: string;
  name: string;
  format: InputFormat;
  sizeBytes: number;
  width?: number;
  height?: number;
  pageCount?: number;
  frameCount?: number;
  hasAlpha?: boolean;
}

export interface OutputFile {
  path: string;
  format: OutputFormat;
  sourceIds: number[];
  page?: number;
}

export interface AddFilesResult {
  added: SourceFile[];
  duplicates: string[];
  rejected: { path: string; error: ConversionError }[];
}

export interface TargetInfo {
  format: OutputFormat;
  applicableTo: number[];
  skipped: number[];
  options: OptionKind[];
  notices: { kind: NoticeKind; sourceIds: number[] }[];
}

export interface TargetsResult {
  targets: TargetInfo[];
}

export interface JobOptions {
  quality?: number;
  pdfDpi?: 72 | 150 | 300;
  svgScale?: 1 | 2 | 4;
  pdfLayout?: "combine" | "separate";
  outputDir?: string | null;
}

export interface StartJobRequest {
  sourceIds: number[];
  target: OutputFormat;
  options: JobOptions;
}

export type ItemStatus = "done" | "failed" | "cancelled" | "skipped";

export interface JobSummary {
  succeeded: number;
  failed: number;
  skipped: number;
  cancelled: number;
}

export type JobEvent =
  | { type: "itemStarted"; sourceId: number }
  | { type: "itemProgress"; sourceId: number; progress: number }
  | {
      type: "itemFinished";
      sourceId: number;
      status: ItemStatus;
      outputs: OutputFile[];
      error?: ConversionError;
      notices: NoticeKind[];
    }
  | {
      type: "jobFinished";
      jobId: number;
      status: "completed" | "cancelled";
      summary: JobSummary;
      combinedOutput?: OutputFile;
    };

/** Error thrown by commands (rejected promise). */
export interface CommandError {
  kind: string;
  message: string;
}

export function isCommandError(e: unknown): e is CommandError {
  return typeof e === "object" && e !== null && "kind" in e && "message" in e;
}

export const addFiles = (paths: string[]) => invoke<AddFilesResult>("add_files", { paths });

export const removeFiles = (ids: number[]) => invoke<void>("remove_files", { ids });

export const getTargets = (ids: number[]) => invoke<TargetsResult>("get_targets", { ids });

export async function startJob(
  request: StartJobRequest,
  onEvent: (event: JobEvent) => void,
): Promise<{ jobId: number }> {
  const channel = new Channel<JobEvent>();
  channel.onmessage = onEvent;
  return invoke<{ jobId: number }>("start_job", { request, onEvent: channel });
}

export const cancelJob = (jobId: number) => invoke<void>("cancel_job", { jobId });

export const cancelItem = (jobId: number, sourceId: number) =>
  invoke<void>("cancel_item", { jobId, sourceId });

export const openOutput = (path: string) => invoke<void>("open_output", { path });

export const revealOutput = (path: string) => invoke<void>("reveal_output", { path });

export const FORMAT_LABELS: Record<Format, string> = {
  jpg: "JPG",
  png: "PNG",
  webp: "WebP",
  avif: "AVIF",
  heic: "HEIC",
  tiff: "TIFF",
  gif: "GIF",
  svg: "SVG",
  pdf: "PDF",
  ico: "ICO",
};
