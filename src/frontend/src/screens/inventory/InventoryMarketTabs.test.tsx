import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import "../../theme/index.css";
import { marketKeys } from "../../api/market";
import { handleCommand } from "../../dev/fixtures";
import type { SetValue } from "../../domain/market";
import { resetMockTrading } from "../../dev/fixtures/trading";
import { installMocks } from "../../dev/installMocks";
import { ToastRegion } from "../../primitives/overlay";
import { closeItemWindow } from "../../state/itemWindow";
import { currentScreen } from "../../state/history";
import { clearRivenFocus } from "../../state/navigation";
import { ItemWindowHost, SET_INFO_SECTIONS } from "../../dev/hosts";
import { InventoryScreen } from "./InventoryScreen";

async function renderScreen(search = "") {
  installMocks(search);
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  // Mod ranks normally arrive by the inventory-update event.
  const screen = await render(
    <QueryClientProvider client={client}>
      <InventoryScreen />
      <ItemWindowHost extraSections={SET_INFO_SECTIONS} />
      <ToastRegion />
    </QueryClientProvider>,
  );
  await userEvent.click(screen.getByRole("tab", { name: "Prime Sets" }));
  return screen;
}

const setCard = (name: string) => page.getByRole("article").filter({ has: page.getByRole("heading", { name, exact: true }) });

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

describe("Inventory: Prime Sets and Mods & Arcanes", () => {
  beforeEach(() => {
    sessionStorage.removeItem("ff-mock-settings");
    localStorage.removeItem("hexdesk.itemWindow.tab");
    resetMockTrading();
  });
  afterEach(() => {
    closeItemWindow();
    clearMocks();
  });

  it("shows prime sets with completion, dupes and prices", async () => {
    const screen = await renderScreen();
    const nova = setCard("Nova Prime");
    await expect.element(nova.getByText("Complete")).toBeVisible();
    await expect.element(nova.getByText("Dupes")).toBeVisible();
    await expect.element(nova.getByRole("definition").first()).toHaveTextContent("176p");
    await expect.element(setCard("Braton Prime").getByText("1 of 5 parts")).toBeVisible();
    await expect.element(screen.getByText(/10 total · 10 shown$/)).toBeVisible();
    await expect.element(nova.getByText("As set")).toBeVisible();
    await expect.element(setCard("Braton Prime").getByText("Owned parts")).toBeVisible();
    await expect.element(setCard("Braton Prime").getByText("None owned. Your relics: Neo S1 Flawless")).toBeInTheDocument();
    await expect.element(setCard("Braton Prime").getByText("None owned. Drops from Axi S2; you own none of them")).toBeInTheDocument();
  });

  it("shows a queued price as loading until the bulk prices arrive", async () => {
    let cached: Record<string, number | null> = {};
    mockWindows("main");
    // The backend values the sets with the prices it has cached.
    mockIPC(
      async (cmd, args) => {
        if (cmd === "wfm_get_cached_prices") return cached;
        const result: unknown = await handleCommand(cmd, args, "default");
        if (cmd !== "get_set_values") return result;
        const values = result as Record<string, SetValue>;
        const nova = values["Nova Prime"];
        return nova ? { ...values, "Nova Prime": { ...nova, set: cached.nova_prime_set ?? null } } : values;
      },
      { shouldMockEvents: true },
    );
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const screen = await render(
      <QueryClientProvider client={client}>
        <InventoryScreen />
      </QueryClientProvider>,
    );
    await userEvent.click(screen.getByRole("tab", { name: "Prime Sets" }));
    const value = setCard("Nova Prime").getByRole("definition").first();
    await expect.element(value).toHaveTextContent("…Loading price");
    cached = { nova_prime_set: 176 };
    // As bulk-prices-updated does (TauriEventBridge).
    await client.invalidateQueries({ queryKey: marketKeys.prices });
    await client.invalidateQueries({ queryKey: marketKeys.setValues });
    await expect.element(value).toHaveTextContent("176p");
  });

  it("filters sets by category, the built item and search", async () => {
    const screen = await renderScreen();
    const nav = screen.getByRole("navigation", { name: "Prime Sets" });
    // The fixture's primes are all Primary weapons.
    await userEvent.click(nav.getByRole("button", { name: /^Warframes/ }));
    await expect.element(screen.getByText("No sets match.")).toBeVisible();
    await userEvent.click(nav.getByRole("button", { name: /^Primary/ }));
    await expect.element(setCard("Nova Prime")).toBeVisible();
    await userEvent.click(nav.getByRole("button", { name: /^All/ }));
    await userEvent.click(screen.getByRole("button", { name: /^Filters/ }));
    await userEvent.click(page.getByRole("group", { name: "Built item" }).getByRole("button", { name: "Owned" }));
    await expect.element(screen.getByText(/ 1 shown$/)).toBeVisible();
    await expect.element(setCard("Paris Prime")).toBeVisible();
    await userEvent.click(page.getByRole("group", { name: "Parts" }).getByRole("button", { name: "Trade for ducats" }));
    await expect.element(screen.getByRole("button", { name: "Filters (2)" })).toBeInTheDocument();
    await userEvent.keyboard("{Escape}");
    await userEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    await expect.element(screen.getByRole("button", { name: "Filters" })).toBeInTheDocument();
    await userEvent.fill(screen.getByRole("searchbox", { name: "Search sets" }), "ash, loki");
    await expect.element(screen.getByText(/ 2 shown$/)).toBeVisible();
  });

  it("opens a part with its order book and copies a whisper", async () => {
    const write = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
    await renderScreen();
    await userEvent.click(setCard("Nova Prime").getByRole("button", { name: /^Barrel/ }));
    await userEvent.click(page.getByRole("dialog", { name: /Nova Prime Barrel/ }).getByRole("tab", { name: "Market" }));
    const sellers = page.getByRole("table", { name: "Sellers of Nova Prime Barrel" });
    await expect.element(sellers.getByRole("row").nth(1)).toBeVisible();
    await expect.element(page.getByRole("dialog", { name: /Nova Prime Barrel/ }).getByRole("button", { name: "warframe.market" })).toBeVisible();
    // The actions are the first column, so a narrow table does not scroll them out of view.
    await expect
      .element(
        sellers
          .getByRole("row")
          .nth(1)
          .getByRole("cell")
          .first()
          .getByRole("button", { name: /^Copy whisper/ }),
      )
      .toBeVisible();
    await userEvent.click(page.getByRole("button", { name: "Copy whisper to Ordis_Fan" }));
    await expect.element(page.getByText("Whisper to Ordis_Fan copied")).toBeVisible();
    expect(write).toHaveBeenCalledWith('/w Ordis_Fan Hi! I want to buy: "Nova Prime Barrel" for 16 platinum. (warframe.market)');
    write.mockRestore();

    await userEvent.click(page.getByRole("tab", { name: "Buyers" }));
    await expect.element(page.getByRole("table", { name: "Buyers of Nova Prime Barrel" })).toBeVisible();
    await expect.element(sellers).not.toBeInTheDocument();
  });

  it("switches between a set and its parts and keeps the tab", async () => {
    await renderScreen();
    await userEvent.click(setCard("Braton Prime").getByRole("button", { name: "Braton Prime", exact: true }));
    const set = page.getByRole("dialog", { name: /Braton Prime Set/ });
    // Selling sits on the Market tab, above the order book.
    await userEvent.click(set.getByRole("tab", { name: "Market" }));
    // The built weapon is not tradable, but its prime set is. Its catalogue
    // flag must not suppress the set's own market target.
    await expect.element(set.getByText("Not tradable")).not.toBeInTheDocument();
    await expect.element(set.getByRole("table", { name: "Sellers of Braton Prime Set" }).getByRole("row").nth(1)).toBeVisible();
    const partsOwned = set.getByRole("definition").filter({ hasText: "1 of 5" });
    await expect.element(partsOwned).toBeVisible();
    await userEvent.click(set.getByRole("tab", { name: "Relics" }));
    await expect.element(set.getByRole("table", { name: "Relics that drop its parts" }).getByRole("row").nth(1)).toBeVisible();
    await userEvent.click(set.getByRole("group", { name: "Braton Prime and its parts" }).getByRole("button", { name: /^Barrel/ }));
    const part = page.getByRole("dialog", { name: /Braton Prime Barrel/ });
    await expect.element(part.getByRole("tab", { name: "Relics" })).toHaveAttribute("aria-selected", "true");
    await expect.element(part.getByRole("table", { name: "Relics that drop it" }).getByRole("row").nth(1)).toBeVisible();
  });

  it("shows the information of the set for a part, but not its trading", async () => {
    await renderScreen();
    await userEvent.click(setCard("Braton Prime").getByRole("button", { name: /^Barrel/ }));
    const part = page.getByRole("dialog", { name: /Braton Prime Barrel/ });
    await userEvent.click(part.getByRole("tab", { name: "Info" }));
    await expect.element(part.getByText("Part of Braton Prime. The information below is about Braton Prime.")).toBeVisible();
    await expect.element(part.getByRole("region", { name: "Stats" }).getByText("Critical chance")).toBeVisible();
    // The built weapon is not tradable, the part is.
    await expect.element(part.getByText("Not tradable")).not.toBeInTheDocument();
    await userEvent.click(part.getByRole("tab", { name: "Market" }));
    await expect.element(part.getByRole("table", { name: "Sellers of Braton Prime Barrel" })).toBeVisible();
  });

  it("finds sets by a part name and says why", async () => {
    const screen = await renderScreen();
    await userEvent.fill(screen.getByRole("searchbox", { name: "Search sets" }), "receiver");
    await expect.element(setCard("Nova Prime").getByText("Part: Receiver")).toBeVisible();
  });

  it("posts an order at a matched price", async () => {
    await renderScreen();
    await userEvent.click(setCard("Nova Prime").getByRole("button", { name: "Nova Prime", exact: true }));
    await userEvent.click(page.getByRole("dialog", { name: /Nova Prime Set/ }).getByRole("tab", { name: "Market" }));
    await userEvent.click(page.getByRole("button", { name: /^Match/ }).first());
    const form = page.getByRole("form", { name: "New order" });
    const price = form.getByRole("spinbutton", { name: "Price (platinum)" });
    await expect.element(price).not.toHaveValue(0);
    await userEvent.click(form.getByText("Hidden", { exact: true }));
    await userEvent.click(form.getByRole("button", { name: "Post order" }));
    await expect.element(page.getByText("Order posted as hidden")).toBeVisible();
    await expect.element(form).not.toBeInTheDocument();
  });

  it("shows the market of the set for a built prime, which cannot be traded itself", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("tab", { name: "Items", exact: true }));
    await userEvent.fill(screen.getByRole("searchbox", { name: "Search items" }), "Braton Prime");
    await userEvent.click(screen.getByRole("button", { name: "Braton Prime", exact: true }));
    const dialog = page.getByRole("dialog", { name: "Braton Prime", exact: true });
    await expect.element(dialog.getByText("Traded as a set")).toBeVisible();
    await userEvent.click(dialog.getByRole("tab", { name: "Market" }));
    await expect.element(dialog.getByText("Braton Prime itself cannot be traded. This is the market of Braton Prime Set.")).toBeVisible();
    await expect.element(dialog.getByRole("table", { name: "Sellers of Braton Prime Set" })).toBeVisible();
  });

  it("shows your own listing of the item and edits it in place", async () => {
    await renderScreen();
    await userEvent.click(setCard("Nova Prime").getByRole("button", { name: "Nova Prime", exact: true }));
    const dialog = page.getByRole("dialog", { name: /Nova Prime Set/ });
    await userEvent.click(dialog.getByRole("tab", { name: "Market" }));
    const listings = dialog.getByRole("region", { name: /^Your listing/ });
    await expect.element(listings.getByText("180p")).toBeVisible();
    await userEvent.click(listings.getByRole("button", { name: "Edit listing: Sell" }));
    await userEvent.fill(listings.getByRole("spinbutton", { name: "Price (platinum)" }), "175");
    await userEvent.click(listings.getByRole("button", { name: "Save listing" }));
    await expect.element(listings.getByText("175p")).toBeVisible();
    // The window stays open: it was not opened from Trading.
    await expect.element(dialog).toBeVisible();
  });

  it("starts a new order at the price the backend gives", async () => {
    await renderScreen();
    await userEvent.click(setCard("Nova Prime").getByRole("button", { name: "Nova Prime", exact: true }));
    const dialog = page.getByRole("dialog", { name: /Nova Prime Set/ });
    await userEvent.click(dialog.getByRole("tab", { name: "Market" }));
    await expect.element(dialog.getByText(/^48h median \d+p$/)).toBeVisible();
    const sell = dialog.getByRole("button", { name: /^Sell at \d+p$/ });
    await expect.element(sell).toBeVisible();
    const price = Number(/(\d+)p$/.exec(sell.element().textContent)?.[1]);
    await userEvent.click(sell);
    await expect.element(page.getByRole("form", { name: "New order" }).getByRole("spinbutton", { name: "Price (platinum)" })).toHaveValue(price);
  });

  it("opens the Foundry recipe and tracking from an Inventory item", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("tab", { name: "Items", exact: true }));
    await userEvent.fill(screen.getByRole("searchbox", { name: "Search items" }), "Soma");
    await userEvent.click(screen.getByRole("button", { name: "Soma", exact: true }));
    const dialog = page.getByRole("dialog", { name: "Soma", exact: true });
    await expect.element(dialog.getByRole("tab", { name: "Info" })).toHaveAttribute("aria-selected", "true");
    await userEvent.click(dialog.getByRole("tab", { name: "Crafting" }));
    await expect.element(dialog.getByRole("treegrid", { name: "Recipe of Soma" })).toBeVisible();
    await userEvent.click(dialog.getByRole("tab", { name: "What I need" }));
    await expect.element(dialog.getByRole("table", { name: "Missing for Soma" }).getByText("Soma Stock")).toBeVisible();
    await userEvent.click(dialog.getByRole("button", { name: "Track Soma" }));
    await expect.element(dialog.getByRole("button", { name: "Stop tracking Soma" })).toHaveAttribute("aria-pressed", "true");
  });

  it("shows mods with copies per rank and opens the market from the price", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("tab", { name: "Mods & Arcanes" }));
    const nav = screen.getByRole("navigation", { name: "Mods & Arcanes" });
    const allMods = nav.getByRole("button", { name: /^All mods/ });
    const primary = nav.getByRole("button", { name: /^Primary/ });
    await userEvent.click(nav.getByRole("button", { name: /^All arcanes/ }));
    await expect.element(screen.getByText("2 shown", { exact: false })).toBeVisible();
    await userEvent.click(allMods);
    await expect.element(screen.getByText("Blind Rage")).toBeVisible();
    await expect.element(screen.getByText("Arcane Energize")).not.toBeInTheDocument();
    await userEvent.click(allMods);
    await expect.element(primary).not.toBeInTheDocument();
    await userEvent.click(allMods);
    await userEvent.click(primary);
    await expect.element(screen.getByText("Rank 10 (max)").first()).toBeVisible();
    await expect.element(screen.getByText("Rifle · Madurai")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: /open the market for Serration$/ }));
    const dialog = page.getByRole("dialog", { name: /Serration/ });
    await expect.element(dialog.getByRole("spinbutton", { name: "Showing rank" })).toHaveValue(0);
  });

  it("uses the toolbar rank filter for owned mod copies", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("tab", { name: "Mods & Arcanes" }));
    await expect.element(screen.getByText("Blind Rage")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Rank: Any" }));
    const rank = page.getByRole("dialog", { name: "Mod rank" });
    await userEvent.click(rank.getByRole("button", { name: "Rank 10" }));
    await userEvent.click(rank.getByRole("button", { name: "Unranked" }));
    await expect.element(screen.getByRole("button", { name: "Rank: Unranked, 10" })).toBeVisible();
    await expect.element(screen.getByRole("button", { name: "Filters", exact: true })).toBeVisible();
    await expect.element(screen.getByText("Serration", { exact: true })).toBeVisible();
    await expect.element(screen.getByText("Blind Rage")).not.toBeInTheDocument();
    await userEvent.click(rank.getByRole("button", { name: "Any rank" }));
    await expect.element(screen.getByText("Blind Rage")).toBeVisible();
  });

  it("shows your own rivens and the veiled ones, and opens a riven in Rivens", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("tab", { name: "Mods & Arcanes" }));
    const nav = screen.getByRole("navigation", { name: "Mods & Arcanes" });
    await userEvent.click(nav.getByRole("button", { name: /^Rivens/ }));
    const lato = setCard("Lato Visi-crita-tis");
    await expect.element(lato.getByText("Pistol riven · Naramon")).toBeVisible();
    await expect.element(lato.getByRole("definition").first()).toHaveTextContent("8/8");
    await expect.element(setCard("Melee Riven Mod").getByText("Challenge to complete")).toBeVisible();
    await expect.element(setCard("Shotgun Riven Mod (Veiled)").getByLabelText("3 owned")).toBeVisible();
    await expect.element(setCard("Rifle Riven Mod (Veiled)").getByLabelText("Not owned")).toBeVisible();
    await expect.element(setCard("Rifle Riven Mod")).not.toBeInTheDocument();

    await userEvent.click(lato.getByRole("button", { name: "Lato Visi-crita-tis" }));
    clearRivenFocus();
    expect(currentScreen()).toBe("rivens");
  });

  it("saves and applies a Prime Sets preset", async () => {
    const screen = await renderScreen();
    const dupes = screen.getByRole("group", { name: "Show" }).getByRole("button", { name: "Dupes" });
    await userEvent.click(dupes);
    await savePreset("Dupes only");
    await userEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    await expect.element(dupes).toHaveAttribute("aria-pressed", "false");
    await applyPreset("Dupes only");
    await expect.element(dupes).toHaveAttribute("aria-pressed", "true");
  });

  it("saves and applies a Mods & Arcanes preset", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("tab", { name: "Mods & Arcanes" }));
    await userEvent.click(screen.getByRole("button", { name: "Filters" }));
    let owned = page.getByRole("dialog", { name: "Filters" }).getByRole("button", { name: "Owned", exact: true });
    await userEvent.click(owned);
    await userEvent.keyboard("{Escape}");
    await savePreset("Owned mods");
    await userEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    await userEvent.click(screen.getByRole("button", { name: "Filters" }));
    owned = page.getByRole("dialog", { name: "Filters" }).getByRole("button", { name: "Owned", exact: true });
    await expect.element(owned).toHaveAttribute("aria-pressed", "false");
    await userEvent.keyboard("{Escape}");
    await applyPreset("Owned mods");
    await userEvent.click(screen.getByRole("button", { name: "Filters (1)" }));
    owned = page.getByRole("dialog", { name: "Filters" }).getByRole("button", { name: "Owned", exact: true });
    await expect.element(owned).toHaveAttribute("aria-pressed", "true");
  });

  it("keeps the filters of a tab, and shows what changed on a mod", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("tab", { name: "Mods & Arcanes" }));
    await userEvent.fill(screen.getByRole("searchbox", { name: "Search mods and arcanes" }), "serr");
    await expect.element(setCard("Serration").getByText(/^\+1 · /)).toBeVisible();
    await userEvent.click(screen.getByRole("tab", { name: "Prime Sets" }));
    await userEvent.click(screen.getByRole("tab", { name: "Mods & Arcanes" }));
    await expect.element(screen.getByRole("searchbox", { name: "Search mods and arcanes" })).toHaveValue("serr");
  });

  it("shows the empty state", async () => {
    const screen = await renderScreen("?scenario=empty");
    await expect.element(screen.getByText("No sets match.")).toBeVisible();
  });
});
