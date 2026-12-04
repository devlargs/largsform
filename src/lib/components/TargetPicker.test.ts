import { render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { describe, expect, it, vi } from "vitest";
import TargetPicker from "./TargetPicker.svelte";
import { targetsFor } from "../test-fixtures";

describe("TargetPicker", () => {
  it("is a radio group named 'Convert to' operable with arrow keys", async () => {
    const user = userEvent.setup();
    const onchange = vi.fn();
    const { container } = render(TargetPicker, {
      props: { targets: targetsFor([1]), value: null, total: 1, onchange },
    });
    const group = screen.getByRole("group", { name: "Convert to" });
    expect(group).toBeInTheDocument();
    const radios = screen.getAllByRole("radio");
    expect(radios.map((r) => (r as HTMLInputElement).value)).toEqual([
      "jpg",
      "png",
      "webp",
      "avif",
    ]);

    await user.tab();
    expect(radios[0]).toHaveFocus();
    await user.keyboard("{ArrowRight}");
    expect(onchange).toHaveBeenLastCalledWith("png");
    expect(await axe(container)).toHaveNoViolations();
  });

  it("explains the empty state", () => {
    render(TargetPicker, { props: { targets: [], value: null, total: 0, onchange: vi.fn() } });
    expect(screen.getByText(/Add a file to see the formats/)).toBeInTheDocument();
  });
});
