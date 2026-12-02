// Thin wrappers over Tauri platform APIs, so components can be tested with this module mocked.
import { convertFileSrc } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";

export const INPUT_EXTENSIONS = [
  "heic",
  "heif",
  "webp",
  "avif",
  "jpg",
  "jpeg",
  "png",
  "tif",
  "tiff",
  "gif",
  "svg",
  "pdf",
];

export async function pickFiles(): Promise<string[]> {
  const result = await open({
    multiple: true,
    filters: [{ name: "Images and PDFs", extensions: INPUT_EXTENSIONS }],
  });
  if (result === null) return [];
  return Array.isArray(result) ? result : [result];
}

export async function pickFolder(): Promise<string | null> {
  const result = await open({ directory: true, multiple: false });
  return typeof result === "string" ? result : null;
}

export type DragState = "over" | "leave" | "drop";

/** Subscribes to OS file drag-and-drop on the window. Returns an unsubscribe function. */
export async function onFileDrop(
  handler: (state: DragState, paths: string[]) => void,
): Promise<() => void> {
  return getCurrentWebview().onDragDropEvent((event) => {
    const p = event.payload;
    if (p.type === "enter" || p.type === "over") handler("over", []);
    else if (p.type === "leave") handler("leave", []);
    else if (p.type === "drop") handler("drop", p.paths);
  });
}

export const thumbnailSrc = (path: string) => convertFileSrc(path);
