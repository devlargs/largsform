// T035: the TS contract types must match the Rust snapshots (contracts/fixtures/*.json).
import { describe, expect, it } from "vitest";
import enums from "../../specs/001-image-conversion-mvp/contracts/fixtures/enums.json";
import addFilesResult from "../../specs/001-image-conversion-mvp/contracts/fixtures/add-files-result.json";
import targetsResult from "../../specs/001-image-conversion-mvp/contracts/fixtures/targets-result.json";
import jobEvents from "../../specs/001-image-conversion-mvp/contracts/fixtures/job-events.json";
import {
  ERROR_KINDS,
  FORMATS,
  NOTICE_KINDS,
  OPTION_KINDS,
  OUTPUT_FORMATS,
  type AddFilesResult,
  type JobEvent,
  type TargetsResult,
} from "./ipc";

const keys = (o: object) => Object.keys(o).sort();

describe("IPC contract", () => {
  it("enum values match Rust", () => {
    expect([...ERROR_KINDS]).toEqual(enums.errorKinds);
    expect([...NOTICE_KINDS]).toEqual(enums.noticeKinds);
    expect([...OPTION_KINDS]).toEqual(enums.optionKinds);
    expect([...FORMATS]).toEqual(enums.formats);
    for (const f of OUTPUT_FORMATS) expect(enums.formats).toContain(f);
  });

  it("AddFilesResult shape", () => {
    const r = addFilesResult as AddFilesResult;
    expect(keys(r)).toEqual(["added", "duplicates", "rejected"]);
    expect(keys(r.added[0]!)).toEqual(
      ["format", "hasAlpha", "height", "id", "name", "path", "sizeBytes", "width"].sort(),
    );
    expect(keys(r.rejected[0]!.error)).toEqual(["kind", "message"]);
  });

  it("TargetsResult shape", () => {
    const r = targetsResult as TargetsResult;
    expect(keys(r.targets[0]!)).toEqual([
      "applicableTo",
      "format",
      "notices",
      "options",
      "skipped",
    ]);
    expect(keys(r.targets[0]!.notices[0]!)).toEqual(["kind", "sourceIds"]);
  });

  it("JobEvent shapes", () => {
    const events = jobEvents as JobEvent[];
    const byType = new Map(events.map((e) => [e.type + ("status" in e ? e.status : ""), e]));
    expect(keys(byType.get("itemStarted")!)).toEqual(["sourceId", "type"]);
    expect(keys(byType.get("itemProgress")!)).toEqual(["progress", "sourceId", "type"]);
    expect(keys(byType.get("itemFinisheddone")!)).toEqual(
      ["notices", "outputs", "sourceId", "status", "type"].sort(),
    );
    expect(keys(byType.get("itemFinishedfailed")!)).toContain("error");
    expect(keys(byType.get("jobFinishedcompleted")!)).toEqual([
      "jobId",
      "status",
      "summary",
      "type",
    ]);
  });
});
