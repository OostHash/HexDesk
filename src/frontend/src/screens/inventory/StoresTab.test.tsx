import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import "../../theme/index.css";
import { itemKeys } from "../../api/items";
import type { StoreTab } from "../../domain/completionist";
import type { ItemSummary } from "../../domain/inventory";
import { MASTERY } from "../../dev/fixtures/completionist";
import { installMocks } from "../../dev/installMocks";
import { closeItemWindow, useItemWindow } from "../../state/itemWindow";
import { StoresTab } from "./StoresTab";

/** The app shell shows the item window; the tests read which item it would show. */
function OpenItem() {
  return <output aria-label="Open item">{useItemWindow()?.item?.uniqueName ?? ""}</output>;
}

async function renderTab(tab: StoreTab = "syndicates", search = "", summaries?: ItemSummary[]) {
  installMocks(search);
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  // Mastery arrives by event in the app; tests seed it directly.
  client.setQueryData(["mastery"], MASTERY);
  if (summaries) client.setQueryData(itemKeys.summaries, summaries);
  return render(
    <QueryClientProvider client={client}>
      <StoresTab tab={tab} />
      <OpenItem />
    </QueryClientProvider>,
  );
}

/** Saves the current filters as a preset through the Presets popover. */
async function savePreset(name: string) {
  await userEvent.click(page.getByRole("button", { name: "Presets" }));
  await userEvent.click(page.getByRole("button", { name: "Save current filters" }));
  await userEvent.fill(page.getByRole("textbox", { name: "Preset name" }), name);
  await userEvent.click(page.getByRole("button", { name: "Save", exact: true }));
  await userEvent.keyboard("{Escape}");
}

/** Applies a saved preset from the Presets popover. */
async function applyPreset(name: string) {
  await userEvent.click(page.getByRole("button", { name: "Presets" }));
  await userEvent.click(page.getByRole("button", { name, exact: true }));
  await userEvent.keyboard("{Escape}");
}

/** Turns Incomplete on or off in the Filters dropdown. */
async function toggleIncomplete() {
  await userEvent.click(page.getByRole("button", { name: /^Filters/ }));
  await userEvent.click(page.getByRole("group", { name: "Ownership" }).getByRole("button", { name: "Incomplete" }));
  await userEvent.keyboard("{Escape}");
}

describe("StoresTab", () => {
  beforeEach(() => {
    sessionStorage.removeItem("ff-mock-settings");
    localStorage.removeItem("ff-page-size-syndicates");
  });
  afterEach(() => {
    clearMocks();
    closeItemWindow();
  });

  const card = (name: string) => page.getByRole("article").filter({ hasText: name });

  it("lists the syndicates by group with their collected percentage", async () => {
    const screen = await renderTab();
    const nav = screen.getByRole("navigation", { name: "Syndicates" });
    await expect.element(nav.getByRole("button", { name: /^Main Syndicates/ })).toBeVisible();
    await expect.element(nav.getByRole("button", { name: /^Open World/ })).toBeVisible();
    // Syndicates whose NPCs sell on the Vendors tab are not listed here.
    await expect.element(nav.getByRole("button", { name: /^Ostron/ })).not.toBeInTheDocument();
    await expect.element(nav.getByRole("button", { name: /^Steel Meridian R2 · 50%/ })).toHaveAttribute("aria-current", "page");
    // A syndicate without standing from a scan shows only its percentage.
    await expect.element(nav.getByRole("button", { name: /^Arbiters of Hexis 0%/ })).toBeVisible();
    await expect.element(nav.getByRole("button", { name: /^Tenno Lab/ })).not.toBeInTheDocument();
  });

  it("shows Inventory cards with the store's rank, standing and status, without headings", async () => {
    const screen = await renderTab();
    const justice = card("Scattered Justice");
    await expect.element(justice.getByText("Hek · Madurai")).toBeVisible();
    await expect.element(justice.getByText(/^R1/)).toBeVisible();
    await expect.element(justice.getByRole("definition").filter({ hasText: "25,000" })).toBeVisible();
    await expect.element(card("Vaykor Hek Blueprint").getByText("Blueprint", { exact: true })).toBeVisible();
    await expect.element(card("Vaykor Hek Blueprint").getByText(/^R5/)).toBeVisible();
    await expect.element(card("Vaykor Marelok").getByText("Blueprint", { exact: true })).not.toBeInTheDocument();
    await expect.element(screen.getByRole("heading", { name: /Brave/ })).not.toBeInTheDocument();
    await expect.element(screen.getByText("Steel Meridian · 3 / 6 collected · 50%")).toBeVisible();
  });

  it("shows your rank and standing above the cards and which items you can buy now", async () => {
    const screen = await renderTab();
    await expect.element(screen.getByText("Rank 2 · Valiant · 30,000 standing · 12,000 left today")).toBeVisible();
    await expect.element(card("Justice Blades").getByText("Can buy")).toBeVisible();
    await expect.element(card("Vigorous Swap").getByText("Can buy")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("navigation", { name: "Syndicates" }).getByRole("button", { name: /^Arbiters of Hexis/ }));
    await expect.element(screen.getByText(/^Standing not read yet/)).toBeVisible();
  });

  it("filters to what you can buy now from the Filters dropdown", async () => {
    const screen = await renderTab();
    await userEvent.click(page.getByRole("button", { name: /^Filters/ }));
    await userEvent.click(page.getByRole("group", { name: "Standing" }).getByRole("button", { name: "Can buy now" }));
    await userEvent.keyboard("{Escape}");
    await expect.element(card("Justice Blades")).toBeVisible();
    await expect.element(card("Vigorous Swap")).not.toBeInTheDocument();
    await expect.element(card("Vaykor Hek Blueprint")).not.toBeInTheDocument();
    await expect.element(screen.getByRole("button", { name: "Filters (1)" })).toBeVisible();
  });

  it("opens another store from the sidebar", async () => {
    const screen = await renderTab();
    await userEvent.click(screen.getByRole("navigation", { name: "Syndicates" }).getByRole("button", { name: /^Arbiters of Hexis/ }));
    await expect.element(screen.getByRole("searchbox", { name: "Search Arbiters of Hexis" })).toBeVisible();
  });

  it("filters to one rank with the rank pills", async () => {
    const screen = await renderTab();
    await userEvent.click(screen.getByRole("group", { name: "Rank" }).getByRole("button", { name: /^R1 ?Brave/ }));
    await expect.element(card("Scattered Justice")).toBeVisible();
    await expect.element(card("Justice Blades")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "All ranks" }));
    await expect.element(card("Justice Blades")).toBeVisible();
  });

  it("filters to one category with the category pills", async () => {
    const screen = await renderTab();
    await userEvent.click(screen.getByRole("group", { name: "Category" }).getByRole("button", { name: /^Mods/ }));
    await expect.element(card("Scattered Justice")).toBeVisible();
    await expect.element(card("Steel Meridian Sigil")).not.toBeInTheDocument();
    await expect.element(card("Vaykor Hek Blueprint")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "All categories" }));
    await expect.element(card("Steel Meridian Sigil")).toBeVisible();
  });

  it("filters to missing items from the Filters dropdown and resets with Clear filters", async () => {
    const screen = await renderTab();
    await toggleIncomplete();
    await expect.element(card("Scattered Justice")).not.toBeInTheDocument();
    await expect.element(screen.getByRole("button", { name: "Filters (1)" })).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    await expect.element(card("Scattered Justice")).toBeVisible();
  });

  it("saves and applies a Syndicates preset", async () => {
    const screen = await renderTab();
    await toggleIncomplete();
    await savePreset("Missing");
    await userEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    await expect.element(card("Scattered Justice")).toBeVisible();
    await applyPreset("Missing");
    await expect.element(card("Scattered Justice")).not.toBeInTheDocument();
  });

  it("searches name and category", async () => {
    const screen = await renderTab();
    await userEvent.fill(screen.getByRole("searchbox", { name: "Search Steel Meridian" }), "sigil");
    await expect.element(screen.getByText("Steel Meridian Sigil")).toBeVisible();
    await expect.element(screen.getByText("Justice Blades")).not.toBeInTheDocument();
  });

  it("shows the labs without group headings and a standing price", async () => {
    const screen = await renderTab("labs");
    const nav = screen.getByRole("navigation", { name: "Labs" });
    await expect.element(nav.getByRole("button", { name: /^Tenno Lab/ })).toBeVisible();
    await expect.element(nav.getByRole("heading")).not.toBeInTheDocument();
    const rhino = card("Rhino Blueprint");
    await expect.element(rhino.getByText("Helminth")).toBeVisible();
    await expect.element(rhino.getByText(/^R\d/)).not.toBeInTheDocument();
    await expect.element(rhino.getByText("Standing")).not.toBeInTheDocument();
    await expect.element(screen.getByRole("group", { name: "Category" })).toBeVisible();
    await expect.element(screen.getByText(/^Standing not read yet/)).not.toBeInTheDocument();
    await userEvent.click(page.getByRole("button", { name: /^Filters/ }));
    await expect.element(page.getByRole("group", { name: "Standing" })).not.toBeInTheDocument();
  });

  it("opens the item window on what a blueprint builds", async () => {
    const vaykorHek: ItemSummary = {
      unique_name: "/Weapons/Meridian/VaykorHek",
      name: "Vaykor Hek",
      category: "Primary",
      owned: 0,
      mastery: 0,
      subsumed: false,
      copies: null,
      market_slug: null,
      prime: false,
      tradeable: false,
      mastered: false,
      collected: false,
      syndicates: [],
      relics: [],
      plat: null,
      ducats_per_plat: null,
    };
    const screen = await renderTab("syndicates", "", [vaykorHek]);
    await userEvent.click(card("Vaykor Hek Blueprint").getByRole("button", { name: "Vaykor Hek Blueprint" }));
    await expect.element(screen.getByRole("status", { name: "Open item" })).toHaveTextContent("/Weapons/Meridian/VaykorHek");
  });

  it("shows a no-data state without stores", async () => {
    const screen = await renderTab("syndicates", "?scenario=empty");
    await expect.element(screen.getByText("No data yet")).toBeVisible();
  });

  it("shows an error with retry instead of an empty list", async () => {
    const screen = await renderTab("syndicates", "?scenario=error");
    await expect.element(screen.getByText("Could not load store data")).toBeVisible();
  });
});
