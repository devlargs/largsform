import { render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { describe, expect, it, vi } from "vitest";
import FileRow from "./FileRow.svelte";
import { row } from "../test-fixtures";
import type { Row } from "../state.svelte";

vi.mock("../platform", () => ({ thumbnailSrc: (p: string) => `asset://${p}` }));
const openOutput = vi.fn();
const revealOutput = vi.fn();
vi.mock("../ipc", async (orig) => ({
  ...(await orig<typeof import("../ipc")>()),
  openOutput: (p: string) => openOutput(p),
  revealOutput: (p: string) => revealOutput(p),
}));

function renderRow(r: Row, busy = false) {
  const onremove = vi.fn();
  const oncancel = vi.fn();
  const list = document.body.appendChild(document.createElement("ul"));
  const view = render(FileRow, { target: list, props: { row: r, busy, onremove, oncancel } });
  return { ...view, container: list, onremove, oncancel };
}

describe("FileRow", () => {
  it.each([
    ["ready", "Ready"],
    ["waiting", "Waiting"],
    ["converting", "Converting"],
    ["done", "Done"],
    ["failed", "Failed"],
    ["cancelled", "Cancelled"],
    ["skipped", "Skipped"],
  ] as const)("renders status %s as text", async (status, label) => {
    const { container } = renderRow(
      row({ status }),
      status === "converting" || status === "waiting",
    );
    expect(screen.getByText(label)).toBeInTheDocument();
    expect(await axe(container)).toHaveNoViolations();
  });

  it("shows name, format and dimensions", () => {
    renderRow(row());
    expect(screen.getByText("IMG_0001.heic")).toBeInTheDocument();
    expect(screen.getByText(/HEIC · 4032×3024 · 2\.2 MB/)).toBeInTheDocument();
  });

  it("shows the error message and details on request", async () => {
    const user = userEvent.setup();
    renderRow(
      row({
        status: "failed",
        error: {
          kind: "corrupt",
          message: "“IMG_0001.heic” appears to be damaged.",
          detail: "bad box",
        },
      }),
    );
    expect(screen.getByText("“IMG_0001.heic” appears to be damaged.")).toBeInTheDocument();
    expect(screen.queryByText("bad box")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Show details" }));
    expect(screen.getByText("bad box")).toBeInTheDocument();
  });

  it("offers Open and Show in folder when done", async () => {
    const user = userEvent.setup();
    renderRow(
      row({
        status: "done",
        progress: 1,
        outputs: [{ path: "/Users/me/Pictures/IMG_0001.jpg", format: "jpg", sourceIds: [1] }],
      }),
    );
    await user.click(screen.getByRole("button", { name: "Open converted IMG_0001.heic" }));
    expect(openOutput).toHaveBeenCalledWith("/Users/me/Pictures/IMG_0001.jpg");
    await user.click(
      screen.getByRole("button", { name: "Show converted IMG_0001.heic in folder" }),
    );
    expect(revealOutput).toHaveBeenCalledWith("/Users/me/Pictures/IMG_0001.jpg");
  });

  it("remove is hidden while busy; cancel shown for active rows", async () => {
    const user = userEvent.setup();
    const { oncancel } = renderRow(row({ status: "converting", progress: 0.4 }), true);
    expect(screen.queryByRole("button", { name: /Remove/ })).not.toBeInTheDocument();
    expect(screen.getByRole("progressbar", { name: "Converting IMG_0001.heic" })).toHaveAttribute(
      "value",
      "40",
    );
    await user.click(screen.getByRole("button", { name: "Cancel IMG_0001.heic" }));
    expect(oncancel).toHaveBeenCalledWith(1);
  });
});
