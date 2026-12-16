import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import "../../theme/index.css";
import { liveKeys } from "../../api/inventory";
import { CRAFTING } from "../../dev/fixtures/inventory";
import { installMocks } from "../../dev/installMocks";
import { InventoryScreen } from "./InventoryScreen";

async function renderScreen(search = "") {
  installMocks(search);
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  // Pushed-only data normally arrives by the inventory-update event.
  client.setQueryData(liveKeys.crafting, CRAFTING);
  return render(
    <QueryClientProvider client={client}>
      <InventoryScreen />
    </QueryClientProvider>,
  );
}

const search = () => page.getByRole("searchbox", { name: "Search items" });

describe("InventoryScreen", () => {
  beforeEach(() => {
    localStorage.removeItem("ff-view-inventory");
    localStorage.removeItem("ff-page-size-inventory");
    localStorage.removeItem("ff-toolbar-filters-inventory");
    sessionStorage.removeItem("ff-mock-settings");
  });
  afterEach(() => {
    clearMocks();
  });

  it("shows a category with mastery, building and zero-quantity items", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("button", { name: /^Warframes/ }));
    const excalibur = screen.getByRole("article").filter({ hasText: "Excalibur" });
    await expect.element(excalibur.getByText("Mastered")).toBeVisible();
    await expect.element(screen.getByRole("article").filter({ hasText: "Rhino" })).toBeVisible();

    await userEvent.click(screen.getByRole("button", { name: /^Secondary/ }));
    await expect.element(screen.getByRole("article").filter({ hasText: "Lato" }).getByText("Building")).toBeVisible();
  });

  it("keeps search, sorting and view controls on separate toolbar rows", async () => {
    const screen = await renderScreen();
    const bounds = (role: "button" | "combobox" | "navigation" | "searchbox", name: string) =>
      screen.getByRole(role, { name, exact: true }).element().getBoundingClientRect();
    await expect.element(screen.getByRole("navigation", { name: "Pagination" })).toBeVisible();
    expect(bounds("button", "Clear filters").left).toBeGreaterThan(bounds("searchbox", "Search items").right);
    expect(bounds("combobox", "Sort").top).toBeGreaterThan(bounds("searchbox", "Search items").bottom);
    expect(bounds("button", "Presets").left).toBeGreaterThan(bounds("combobox", "Sort").right);
    expect(bounds("button", "View settings").top).toBeGreaterThan(bounds("button", "Presets").bottom);
    expect(bounds("navigation", "Pagination").top).toBeGreaterThan(bounds("button", "View settings").bottom);
  });

  it("sorts the whole list by a column, not only the page on screen", async () => {
    localStorage.setItem("ff-view-inventory", "list");
    localStorage.setItem("ff-page-size-inventory", "60");
    const screen = await renderScreen();
    const table = screen.getByRole("table", { name: "Inventory" });
    const firstItem = () => table.getByRole("row").nth(1).getByRole("button", { name: /./ }).nth(1).element().textContent;
    const header = table.getByRole("columnheader", { name: "Item" });
    await userEvent.click(screen.getByRole("button", { name: "Next" }));
    await userEvent.click(header.getByRole("button"));
    await userEvent.click(header.getByRole("button"));
    await expect.element(header).toHaveAttribute("aria-sort", "descending");
    await expect.element(screen.getByText(/Page 1 of 4/)).toBeVisible();
    const last = firstItem();

    // The Sort list takes over again, and gives the same item first for the same order.
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Sort" }), "name-desc");
    await expect.element(header).toHaveAttribute("aria-sort", "none");
    expect(firstItem()).toBe(last);
  });

  it("pages long lists, remembers the page size and starts over on new filters", async () => {
    const screen = await renderScreen();
    await expect.element(screen.getByText("Page 1 of 2 · 239 items")).toBeVisible();
    const cards = screen.getByRole("article");
    await expect.element(cards).toHaveLength(120);
    await userEvent.click(screen.getByRole("button", { name: "Next" }));
    await expect.poll(() => cards.elements().length).toBe(119);
    // A bigger page keeps the first item you were on in view and is remembered.
    await userEvent.click(screen.getByRole("button", { name: "View settings" }));
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Per page" }), "240");
    await expect.poll(() => cards.elements().length).toBe(239);
    expect(localStorage.getItem("ff-page-size-inventory")).toBe("240");
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Per page" }), "60");
    await expect.element(screen.getByText(/Page 1 of 4/)).toBeVisible();
    await userEvent.keyboard("{Escape}");
    await userEvent.click(screen.getByRole("button", { name: "Next" }));
    await expect.element(screen.getByText(/Page 2 of 4/)).toBeVisible();
    await userEvent.fill(search(), "e");
    await expect.element(screen.getByText(/Page 1 of/)).toBeVisible();
  });

  it("shows mod copies per rank and filters by rank", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("button", { name: /^Mods/ }));
    const serration = screen.getByRole("article").filter({ hasText: "Serration" });
    await expect.element(serration.getByRole("definition").first()).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: /^Rank: Any/ }));
    await userEvent.click(screen.getByRole("button", { name: "Rank 10" }));
    await expect.element(screen.getByText("2 items")).toBeVisible();
  });

  it("searches with comma-separated terms and filters owned items", async () => {
    const screen = await renderScreen();
    await userEvent.fill(search(), "ferrite, plastids");
    await expect.element(screen.getByText("2 items")).toBeVisible();
    await userEvent.fill(search(), "rhino");
    await userEvent.click(screen.getByRole("button", { name: "Filters" }));
    await userEvent.click(page.getByRole("dialog", { name: "Filters" }).getByRole("button", { name: "Owned", exact: true }));
    await expect.element(screen.getByText("No items found.")).toBeVisible();
  });

  it("shows recent changes", async () => {
    const screen = await renderScreen();
    await userEvent.fill(search(), "ferrite");
    await expect.element(screen.getByRole("article").getByText(/\+250/)).toBeVisible();
  });

  it("toggles a favourite and saves it in the settings", async () => {
    const screen = await renderScreen();
    await userEvent.fill(search(), "soma");
    await userEvent.click(screen.getByRole("button", { name: "Add Soma to the modular window" }));
    await expect.element(screen.getByRole("button", { name: "Remove Soma from the modular window" })).toHaveAttribute("aria-pressed", "true");
  });

  it("switches to the list view and remembers it", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByTitle("List", { exact: true }));
    await expect.element(screen.getByRole("table", { name: "Inventory" })).toBeVisible();
    expect(localStorage.getItem("ff-view-inventory")).toBe("list");
  });

  it("saves the current filters as a preset and clears them", async () => {
    const screen = await renderScreen();
    const primeChip = () =>
      page.getByRole("dialog", { name: "Filters" }).getByRole("group", { name: "Type" }).getByRole("button", { name: "Prime", exact: true });
    await userEvent.click(screen.getByRole("button", { name: /^Filters/ }));
    await userEvent.click(primeChip());
    await userEvent.keyboard("{Escape}");
    await userEvent.click(screen.getByRole("button", { name: "Presets" }));
    await userEvent.click(page.getByRole("button", { name: "Save current filters" }));
    await userEvent.fill(page.getByRole("textbox", { name: "Preset name" }), "Primes");
    await userEvent.click(page.getByRole("button", { name: "Save", exact: true }));
    const presetDialog = page.getByRole("dialog", { name: "Inventory presets" });
    await userEvent.click(presetDialog.getByRole("button", { name: "Pin Primes" }));
    await userEvent.keyboard("{Escape}");
    const pinned = screen.getByRole("button", { name: "Primes" });
    await expect.element(pinned).toBeVisible();
    const presetsButton = screen.getByRole("button", { name: "Presets" }).element();
    expect(presetsButton.compareDocumentPosition(pinned.element()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

    await userEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    await userEvent.click(screen.getByRole("button", { name: /^Filters/ }));
    await expect.element(primeChip()).toHaveAttribute("aria-pressed", "false");
    await userEvent.keyboard("{Escape}");
    await expect.element(screen.getByRole("button", { name: "Restore filters" })).toBeVisible();

    // New filters after a clear are cleared, not replaced by the old ones.
    const search = screen.getByRole("searchbox", { name: "Search items" });
    await userEvent.fill(search, "fer");
    await userEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    await expect.element(search).toHaveValue("");
  });

  it("sorts by the latest change while Changed recently is on", async () => {
    const screen = await renderScreen();
    const sort = screen.getByRole("combobox", { name: "Sort" });
    const recentChip = page.getByRole("dialog", { name: "Filters" }).getByRole("button", { name: "Changed recently" });
    const names = () =>
      screen
        .getByRole("article")
        .getByRole("heading")
        .elements()
        .map((heading) => heading.textContent);
    await userEvent.selectOptions(sort, "name-asc");
    await userEvent.click(screen.getByRole("button", { name: /^Filters/ }));
    await userEvent.click(recentChip);
    await expect.element(sort).toHaveValue("recent");
    await expect.poll(names).toEqual(["Ferrite", "Orokin Cell", "Serration", "Plastids"]);
    await userEvent.click(recentChip);
    await expect.element(sort).toHaveValue("name-asc");
  });

  it("turns an active preset off with a second click", async () => {
    const screen = await renderScreen();
    const primeChip = () =>
      page.getByRole("dialog", { name: "Filters" }).getByRole("group", { name: "Type" }).getByRole("button", { name: "Prime", exact: true });
    await userEvent.click(screen.getByRole("button", { name: /^Filters/ }));
    await userEvent.click(primeChip());
    await userEvent.keyboard("{Escape}");
    await userEvent.click(screen.getByRole("button", { name: "Presets" }));
    await userEvent.click(page.getByRole("button", { name: "Save current filters" }));
    await userEvent.fill(page.getByRole("textbox", { name: "Preset name" }), "Primes");
    await userEvent.click(page.getByRole("button", { name: "Save", exact: true }));
    await userEvent.keyboard("{Escape}");
    await userEvent.click(screen.getByRole("button", { name: /^Filters/ }));
    await userEvent.click(primeChip());
    await expect.element(primeChip()).toHaveAttribute("aria-pressed", "false");
    await userEvent.keyboard("{Escape}");

    await userEvent.click(screen.getByRole("button", { name: "Presets" }));
    const preset = page.getByRole("button", { name: "Primes" });
    await userEvent.click(preset);
    await userEvent.keyboard("{Escape}");
    await userEvent.click(screen.getByRole("button", { name: /^Filters/ }));
    await expect.element(primeChip()).toHaveAttribute("aria-pressed", "true");
    await userEvent.keyboard("{Escape}");
    // "Restore previous filters" is off by default: the second click clears the preset's filters.
    await userEvent.click(screen.getByRole("button", { name: "Presets" }));
    await userEvent.click(preset);
    await userEvent.keyboard("{Escape}");
    await userEvent.click(screen.getByRole("button", { name: /^Filters/ }));
    await expect.element(primeChip()).toHaveAttribute("aria-pressed", "false");
  });

  it("shows an empty inventory", async () => {
    const screen = await renderScreen("?scenario=empty");
    await expect.element(screen.getByText("No items found.")).toBeVisible();
  });

  it("has the syndicate stores, the research labs and the vendors as tabs of their own", async () => {
    const screen = await renderScreen();
    const tabs = screen.getByRole("tablist", { name: "Inventory" }).getByRole("tab");
    await expect
      .poll(() => tabs.elements().map((t) => t.textContent))
      .toEqual(["Items", "Prime Sets", "Mods & Arcanes", "Syndicates", "Labs", "Vendors"]);
    await userEvent.click(screen.getByRole("tab", { name: "Labs" }));
    await expect.element(screen.getByRole("navigation", { name: "Labs" })).toBeVisible();
    await userEvent.click(screen.getByRole("tab", { name: "Vendors" }));
    await expect.element(screen.getByRole("navigation", { name: "Vendors" })).toBeVisible();
  });
});
