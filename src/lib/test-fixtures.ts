// Shared fixtures for UI tests.
import type { SourceFile, TargetInfo } from "./ipc";
import type { Row } from "./state.svelte";

export const heic: SourceFile = {
  id: 1,
  path: "/Users/me/Pictures/IMG_0001.heic",
  name: "IMG_0001.heic",
  format: "heic",
  sizeBytes: 2_345_678,
  width: 4032,
  height: 3024,
  hasAlpha: false,
};

export const png: SourceFile = {
  id: 2,
  path: "/Users/me/Pictures/logo.png",
  name: "logo.png",
  format: "png",
  sizeBytes: 12_000,
  width: 512,
  height: 512,
  hasAlpha: true,
};

export const targetsFor = (ids: number[]): TargetInfo[] =>
  (["jpg", "png", "webp", "avif"] as const).map((format) => ({
    format,
    applicableTo: ids,
    skipped: [],
    options: format === "png" ? [] : ["quality"],
    notices:
      format === "jpg" && ids.includes(2)
        ? [{ kind: "transparencyFlattened", sourceIds: [2] }]
        : [],
  }));

export const row = (overrides: Partial<Row> = {}): Row => ({
  file: heic,
  status: "ready",
  progress: 0,
  outputs: [],
  notices: [],
  ...overrides,
});
