// UI state (Svelte 5 runes). One store for the file list, target, options and running job.
import {
  FORMAT_LABELS,
  type ConversionError,
  type JobEvent,
  type JobOptions,
  type JobSummary,
  type NoticeKind,
  type OutputFile,
  type OutputFormat,
  type SourceFile,
  type TargetInfo,
} from "./ipc";

export type RowStatus =
  "ready" | "waiting" | "converting" | "done" | "failed" | "cancelled" | "skipped";

export interface Row {
  file: SourceFile;
  status: RowStatus;
  progress: number;
  outputs: OutputFile[];
  error?: ConversionError;
  notices: NoticeKind[];
}

export interface Options {
  quality: number;
  pdfDpi: 72 | 150 | 300;
  svgScale: 1 | 2 | 4;
  pdfLayout: "combine" | "separate";
  outputDir: string | null;
}

export const DEFAULT_OPTIONS: Options = {
  quality: 90,
  pdfDpi: 150,
  svgScale: 1,
  pdfLayout: "combine",
  outputDir: null,
};

export const STATUS_LABELS: Record<RowStatus, string> = {
  ready: "Ready",
  waiting: "Waiting",
  converting: "Converting",
  done: "Done",
  failed: "Failed",
  cancelled: "Cancelled",
  skipped: "Skipped",
};

export class AppStore {
  rows = $state<Row[]>([]);
  targets = $state<TargetInfo[]>([]);
  target = $state<OutputFormat | null>(null);
  options = $state<Options>({ ...DEFAULT_OPTIONS });
  jobId = $state<number | null>(null);
  running = $state(false);
  cancelling = $state(false);
  summary = $state<JobSummary | null>(null);
  combinedOutput = $state<OutputFile | null>(null);
  /** Latest message for the live region; `seq` changes so identical messages are re-announced. */
  announcement = $state({ text: "", seq: 0 });

  get selectedTarget(): TargetInfo | undefined {
    return this.targets.find((t) => t.format === this.target);
  }

  get canConvert(): boolean {
    return (
      !this.running && this.target !== null && (this.selectedTarget?.applicableTo.length ?? 0) > 0
    );
  }

  announce(text: string) {
    this.announcement = { text, seq: this.announcement.seq + 1 };
  }

  addFiles(files: SourceFile[]) {
    for (const file of files) {
      this.rows.push({ file, status: "ready", progress: 0, outputs: [], notices: [] });
    }
  }

  removeFile(id: number) {
    this.rows = this.rows.filter((r) => r.file.id !== id);
  }

  clear() {
    this.rows = [];
    this.targets = [];
    this.target = null;
    this.summary = null;
    this.combinedOutput = null;
  }

  /** Moves a row up (-1) or down (+1). Returns the new 1-based position. */
  move(id: number, delta: -1 | 1): number {
    const i = this.rows.findIndex((r) => r.file.id === id);
    const j = i + delta;
    if (i < 0 || j < 0 || j >= this.rows.length) return i + 1;
    const [row] = this.rows.splice(i, 1);
    if (row) this.rows.splice(j, 0, row);
    return j + 1;
  }

  setTargets(targets: TargetInfo[]) {
    this.targets = targets;
    if (this.target && !targets.some((t) => t.format === this.target)) this.target = null;
  }

  jobOptions(): JobOptions {
    const o = this.options;
    return {
      quality: o.quality,
      pdfDpi: o.pdfDpi,
      svgScale: o.svgScale,
      pdfLayout: o.pdfLayout,
      outputDir: o.outputDir,
    };
  }

  /** Resets rows for a new job. Called before `startJob`, since events can arrive before it returns. */
  beginJob() {
    this.jobId = null;
    this.running = true;
    this.cancelling = false;
    this.summary = null;
    this.combinedOutput = null;
    for (const r of this.rows) {
      r.status = "waiting";
      r.progress = 0;
      r.outputs = [];
      r.error = undefined;
      r.notices = [];
    }
  }

  private row(id: number): Row | undefined {
    return this.rows.find((r) => r.file.id === id);
  }

  handleEvent(e: JobEvent) {
    switch (e.type) {
      case "itemStarted": {
        const r = this.row(e.sourceId);
        if (r) r.status = "converting";
        break;
      }
      case "itemProgress": {
        const r = this.row(e.sourceId);
        if (r) r.progress = e.progress;
        break;
      }
      case "itemFinished": {
        const r = this.row(e.sourceId);
        if (!r) break;
        r.status = e.status;
        r.outputs = e.outputs;
        r.error = e.error;
        r.notices = e.notices;
        r.progress = e.status === "done" ? 1 : r.progress;
        if (this.rows.length === 1) {
          const fmt = this.target ? FORMAT_LABELS[this.target] : "";
          if (e.status === "done") this.announce(`Converted ${r.file.name} to ${fmt}.`);
          else if (e.status === "failed" && e.error) this.announce(e.error.message);
        }
        break;
      }
      case "jobFinished": {
        this.running = false;
        this.cancelling = false;
        this.summary = e.summary;
        this.combinedOutput = e.combinedOutput ?? null;
        // Items the job never reached are cancelled.
        for (const r of this.rows) if (r.status === "waiting") r.status = "cancelled";
        if (e.status === "cancelled") this.announce("Conversion cancelled.");
        else if (this.rows.length > 1) this.announce(summaryText(e.summary));
        break;
      }
    }
  }
}

export function summaryText(s: JobSummary): string {
  const parts = [`${s.succeeded} converted`, `${s.failed} failed`, `${s.skipped} skipped`];
  if (s.cancelled > 0) parts.push(`${s.cancelled} cancelled`);
  return parts.join(", ") + ".";
}

export const store = new AppStore();
