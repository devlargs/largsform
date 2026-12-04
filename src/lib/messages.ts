// Plain-language text for notices and options (FR-016, Constitution V).
import type { NoticeKind } from "./ipc";

export const NOTICE_TEXT: Record<NoticeKind, string> = {
  transparencyFlattened:
    "Transparent areas will become white, because this format doesn't support transparency.",
  stylizedTrace:
    "Photos become a stylized, poster-like drawing when converted to SVG. Logos and flat graphics work best.",
  metadataDropped:
    "Camera details and location can't be stored in this format, so they won't be kept.",
  firstFrameOnly: "Only the first frame of animated images will be converted.",
  firstImageOnly: "Only the first image will be converted from files that contain several.",
  externalSvgResourcesSkipped:
    "Images linked from outside the SVG file won't be loaded, to keep your files private.",
};

export function noticeText(kind: NoticeKind, count: number, total: number): string {
  const base = NOTICE_TEXT[kind];
  return total > 1 ? `${base} (${count} of ${total} files)` : base;
}

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}
