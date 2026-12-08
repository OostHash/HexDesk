import { useState } from "react";
import { beforeEach, describe, expect, it } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import "../theme/index.css";
import { Chip } from "../primitives/display";
import { ToolbarFilters, type ToolbarFilterGroup } from "./ToolbarFilters";

function Demo() {
  const [alpha, setAlpha] = useState(false);
  const [beta, setBeta] = useState(false);
  const groups: ToolbarFilterGroup[] = [
    {
      label: "Example",
      filters: [
        {
          id: "alpha",
          label: "Alpha",
          content: (
            <Chip active={alpha} onActiveChange={setAlpha}>
              Alpha
            </Chip>
          ),
        },
        {
          id: "beta",
          label: "Beta",
          content: (
            <Chip active={beta} onActiveChange={setBeta}>
              Beta
            </Chip>
          ),
        },
      ],
    },
  ];
  return (
    <div className="flex items-center gap-2">
      <ToolbarFilters screen="inventory" active={Number(alpha) + Number(beta)} groups={groups} afterFilters={<button type="button">Rank</button>} />
    </div>
  );
}

describe("ToolbarFilters", () => {
  beforeEach(() => {
    localStorage.removeItem("ff-toolbar-filters-inventory");
  });

  it("keeps a placed filter in the popover while editing and hides it there afterwards", async () => {
    await render(<Demo />);
    await userEvent.click(page.getByRole("button", { name: "Filters" }));
    const dialog = page.getByRole("dialog", { name: "Filters" });
    await userEvent.click(dialog.getByRole("button", { name: "Edit toolbar filters" }));
    await userEvent.click(dialog.getByRole("button", { name: "Alpha", pressed: false }));

    await expect.element(dialog.getByRole("button", { name: "Alpha", pressed: true })).toBeVisible();
    await expect.element(page.getByRole("group", { name: "Alpha" }).getByRole("button", { name: "Alpha" })).toBeVisible();
    await userEvent.click(dialog.getByRole("button", { name: "Finish editing toolbar filters" }));
    await expect.element(dialog.getByRole("button", { name: "Alpha" })).not.toBeInTheDocument();
    expect(localStorage.getItem("ff-toolbar-filters-inventory")).toBe('["alpha"]');
  });

  it("uses placement order for the toolbar", async () => {
    await render(<Demo />);
    await userEvent.click(page.getByRole("button", { name: "Filters" }));
    const dialog = page.getByRole("dialog", { name: "Filters" });
    await userEvent.click(dialog.getByRole("button", { name: "Edit toolbar filters" }));
    await userEvent.click(dialog.getByRole("button", { name: "Beta", pressed: false }));
    await userEvent.click(dialog.getByRole("button", { name: "Alpha", pressed: false }));

    expect(
      page
        .getByRole("group")
        .all()
        .map((group) => group.element().getAttribute("aria-label")),
    ).toEqual(["Beta", "Alpha"]);
    const rank = page.getByRole("button", { name: "Rank" }).element();
    const beta = page.getByRole("group", { name: "Beta" }).getByRole("button", { name: "Beta" }).element();
    expect(rank.compareDocumentPosition(beta) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(localStorage.getItem("ff-toolbar-filters-inventory")).toBe('["beta","alpha"]');
  });

  it("reorders placed filters by dragging without crossing the fixed control", async () => {
    await render(<Demo />);
    await userEvent.click(page.getByRole("button", { name: "Filters" }));
    const dialog = page.getByRole("dialog", { name: "Filters" });
    await userEvent.click(dialog.getByRole("button", { name: "Edit toolbar filters" }));
    await userEvent.click(dialog.getByRole("button", { name: "Alpha", pressed: false }));
    await userEvent.click(dialog.getByRole("button", { name: "Beta", pressed: false }));

    const alpha = page.getByRole("group", { name: "Alpha" });
    const beta = page.getByRole("group", { name: "Beta" });
    const handle = alpha.getByRole("button", { name: "Reorder Alpha" });
    await expect.element(handle).toBeVisible();
    await userEvent.dragAndDrop(handle, beta, {
      targetPosition: { x: beta.element().clientWidth - 1, y: beta.element().clientHeight / 2 },
    });

    await expect.poll(() => localStorage.getItem("ff-toolbar-filters-inventory")).toBe('["beta","alpha"]');
    expect(
      page
        .getByRole("group")
        .all()
        .map((group) => group.element().getAttribute("aria-label")),
    ).toEqual(["Beta", "Alpha"]);
    const filters = page.getByRole("button", { name: "Filters" }).element();
    const rank = page.getByRole("button", { name: "Rank" }).element();
    const placed = page.getByRole("group", { name: "Beta" }).element();
    expect(filters.compareDocumentPosition(rank) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(rank.compareDocumentPosition(placed) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("reorders placed filters from the drag handle with the arrow keys", async () => {
    await render(<Demo />);
    await userEvent.click(page.getByRole("button", { name: "Filters" }));
    const dialog = page.getByRole("dialog", { name: "Filters" });
    await userEvent.click(dialog.getByRole("button", { name: "Edit toolbar filters" }));
    await userEvent.click(dialog.getByRole("button", { name: "Alpha", pressed: false }));
    await userEvent.click(dialog.getByRole("button", { name: "Beta", pressed: false }));

    const handle = page.getByRole("button", { name: "Reorder Alpha" });
    await userEvent.click(handle);
    await userEvent.keyboard("{ArrowRight}");

    await expect.poll(() => localStorage.getItem("ff-toolbar-filters-inventory")).toBe('["beta","alpha"]');
    expect(
      page
        .getByRole("group")
        .all()
        .map((group) => group.element().getAttribute("aria-label")),
    ).toEqual(["Beta", "Alpha"]);
  });
});
