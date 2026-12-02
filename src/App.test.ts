import { render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import type { JobEvent, StartJobRequest } from "./lib/ipc";
import { store } from "./lib/state.svelte";
import { heic, png, targetsFor } from "./lib/test-fixtures";

const ipc = vi.hoisted(() => ({
  addFiles: vi.fn(),
  removeFiles: vi.fn(async () => {}),
  getTargets: vi.fn(),
  startJob: vi.fn(),
  cancelJob: vi.fn(async () => {}),
  cancelItem: vi.fn(async () => {}),
  openOutput: vi.fn(async () => {}),
  revealOutput: vi.fn(async () => {}),
}));
vi.mock("./lib/ipc", async (orig) => ({ ...(await orig<typeof import("./lib/ipc")>()), ...ipc }));

const platform = vi.hoisted(() => ({
  pickFiles: vi.fn(async () => ["/Users/me/Pictures/IMG_0001.heic"]),
  pickFolder: vi.fn(async () => null),
  onFileDrop: vi.fn(async () => () => {}),
  thumbnailSrc: (p: string) => `asset://${p}`,
}));
vi.mock("./lib/platform", () => platform);

let emit: (e: JobEvent) => void = () => {};

function liveRegion() {
  return screen.getByRole("status");
}

beforeEach(() => {
  store.clear();
  store.running = false;
  store.jobId = null;
  store.announcement = { text: "", seq: 0 };
  vi.clearAllMocks();
  ipc.addFiles.mockResolvedValue({ added: [heic], duplicates: [], rejected: [] });
  ipc.getTargets.mockImplementation(async (ids: number[]) => ({ targets: targetsFor(ids) }));
  ipc.startJob.mockImplementation(async (_req: StartJobRequest, onEvent: (e: JobEvent) => void) => {
    emit = onEvent;
    return { jobId: 7 };
  });
});

async function addAndPick(user: ReturnType<typeof userEvent.setup>) {
  await user.tab(); // skip link
  await user.tab(); // Add files…
  expect(screen.getByRole("button", { name: "Add files…" })).toHaveFocus();
  await user.keyboard("{Enter}");
  await screen.findByText("IMG_0001.heic");
  // Tab to the first radio and pick JPG with the keyboard.
  const jpg = screen.getByRole("radio", { name: "JPG" });
  while (document.activeElement !== jpg) await user.tab();
  await user.keyboard(" ");
  await waitFor(() => expect(jpg).toBeChecked());
}

describe("App single-file flow", () => {
  it("empty state is accessible", async () => {
    const { container } = render(App);
    expect(screen.getByRole("button", { name: "Add files…" })).toBeInTheDocument();
    expect(await axe(container)).toHaveNoViolations();
  });

  it("keyboard-only add → target → convert → done, focus moves to Open", async () => {
    const user = userEvent.setup();
    const { container } = render(App);
    await addAndPick(user);
    expect(await axe(container)).toHaveNoViolations();

    const convert = screen.getByRole("button", { name: "Convert to JPG" });
    while (document.activeElement !== convert) await user.tab();
    await user.keyboard("{Enter}");

    expect(ipc.startJob).toHaveBeenCalledWith(
      expect.objectContaining({
        sourceIds: [1],
        target: "jpg",
        options: expect.objectContaining({ quality: 90 }),
      }),
      expect.any(Function),
    );
    emit({ type: "itemStarted", sourceId: 1 });
    emit({ type: "itemProgress", sourceId: 1, progress: 0.5 });
    await screen.findByText("Converting");
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
    expect(await axe(container)).toHaveNoViolations();

    emit({
      type: "itemFinished",
      sourceId: 1,
      status: "done",
      outputs: [{ path: "/Users/me/Pictures/IMG_0001.jpg", format: "jpg", sourceIds: [1] }],
      notices: [],
    });
    emit({
      type: "jobFinished",
      jobId: 7,
      status: "completed",
      summary: { succeeded: 1, failed: 0, skipped: 0, cancelled: 0 },
    });

    const open = await screen.findByRole("button", { name: "Open converted IMG_0001.heic" });
    await waitFor(() => expect(open).toHaveFocus());
    await waitFor(() => expect(liveRegion()).toHaveTextContent("Converted IMG_0001.heic to JPG."));
    expect(screen.getByText("Done")).toBeInTheDocument();
    expect(await axe(container)).toHaveNoViolations();
  });

  it("cancel during conversion", async () => {
    const user = userEvent.setup();
    render(App);
    await addAndPick(user);
    await user.click(screen.getByRole("button", { name: "Convert to JPG" }));
    emit({ type: "itemStarted", sourceId: 1 });

    const cancel = await screen.findByRole("button", { name: "Cancel" });
    await waitFor(() => expect(cancel).toHaveFocus());
    await user.keyboard("{Enter}");
    expect(ipc.cancelJob).toHaveBeenCalledWith(7);

    emit({ type: "itemFinished", sourceId: 1, status: "cancelled", outputs: [], notices: [] });
    emit({
      type: "jobFinished",
      jobId: 7,
      status: "cancelled",
      summary: { succeeded: 0, failed: 0, skipped: 0, cancelled: 1 },
    });
    await screen.findByText("Cancelled");
    await waitFor(() => expect(liveRegion()).toHaveTextContent("Conversion cancelled."));
    expect(screen.getByRole("button", { name: "Convert to JPG" })).toBeEnabled();
  });

  it("failed conversion shows and announces the message", async () => {
    const user = userEvent.setup();
    const { container } = render(App);
    await addAndPick(user);
    await user.click(screen.getByRole("button", { name: "Convert to JPG" }));
    const message = "“IMG_0001.heic” appears to be damaged or incomplete, so it couldn't be read.";
    emit({ type: "itemStarted", sourceId: 1 });
    emit({
      type: "itemFinished",
      sourceId: 1,
      status: "failed",
      outputs: [],
      error: { kind: "corrupt", message },
      notices: [],
    });
    emit({
      type: "jobFinished",
      jobId: 7,
      status: "completed",
      summary: { succeeded: 0, failed: 1, skipped: 0, cancelled: 0 },
    });
    expect(await screen.findByText(message)).toBeInTheDocument();
    expect(screen.getByText("Failed")).toBeInTheDocument();
    await waitFor(() => expect(liveRegion()).toHaveTextContent(message));
    expect(await axe(container)).toHaveNoViolations();
  });

  it("shows notices and announces rejected files", async () => {
    const user = userEvent.setup();
    ipc.addFiles.mockResolvedValue({
      added: [png],
      duplicates: [],
      rejected: [
        {
          path: "/x/notes.txt",
          error: { kind: "unsupported", message: "“notes.txt” isn't a supported file." },
        },
      ],
    });
    const { container } = render(App);
    await user.click(screen.getByRole("button", { name: "Add files…" }));
    expect(await screen.findByText("“notes.txt” isn't a supported file.")).toBeInTheDocument();
    await user.click(screen.getByRole("radio", { name: "JPG" }));
    expect(await screen.findByText(/Transparent areas will become white/)).toBeInTheDocument();
    expect(screen.getByLabelText("Quality")).toHaveValue("90");
    expect(await axe(container)).toHaveNoViolations();
  });
});
