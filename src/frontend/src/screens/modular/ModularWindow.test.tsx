import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { afterEach, expect, it, vi } from "vitest";
import { page } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react";
import { ItemLinksContext } from "../../patterns/ItemLink";
import { ModularWindow } from "./ModularWindow";

afterEach(async () => {
  await cleanup();
  clearMocks();
});

/** What the backend owns of each item in this test. */
const OWNED: Readonly<Record<string, number>> = { "/ferrite": 150, "/serration": 3 };

/** What a recipe takes of one part, with what is owned of it, as get_recipes_bulk gives it. */
const need = (unique_name: string, name: string, needed = 1) => {
  const owned = OWNED[unique_name] ?? 0;
  return { unique_name, name, needed, owned, short: Math.max(0, needed - owned) };
};

/** A recipe as get_recipes_bulk gives it; only the tracked needs matter here. */
const recipe = (tracked: ReturnType<typeof need>[]) => ({ components: [], ready: false, shopping: [], tracked, tracked_status: "none" });

/** An item with what is owned of it, as the backend's summaries give it. */
const summary = (unique_name: string, name: string, category: string) => ({
  unique_name,
  name,
  category,
  owned: OWNED[unique_name] ?? 0,
  mastery: 0,
  subsumed: false,
  copies: null,
  market_slug: null,
});

/** A backend whose settings file merges saves, like the real one. */
function setup(initial: Record<string, unknown>) {
  let settings: Record<string, unknown> = { ...initial };
  mockWindows("main");
  mockIPC((cmd, args) => {
    switch (cmd) {
      case "load_settings":
        return JSON.stringify(settings);
      case "save_settings":
        settings = { ...settings, ...(JSON.parse((args as { json: string }).json) as Record<string, unknown>) };
        return null;
      case "get_craftable_items":
        return [summary("/braton", "Braton Prime", "Primary"), summary("/volt", "Volt", "Warframes")];
      case "get_recipes_bulk":
        return {
          "/braton": recipe([need("/bp", "Braton Prime Blueprint"), need("/ferrite", "Ferrite", 100)]),
          "/volt": recipe([need("/voltBp", "Volt Blueprint")]),
        };
      case "get_item_summaries":
        return [summary("/serration", "Serration", "Mods"), summary("/ferrite", "Ferrite", "Resources")];
      case "fetch_worldstate":
        return {};
      default:
        return null;
    }
  });
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return { client, saved: () => settings };
}

const mount = (client: QueryClient) =>
  render(
    <QueryClientProvider client={client}>
      <ModularWindow />
    </QueryClientProvider>,
  );

it("shows what tracked items still need, and all of it on request", async () => {
  const { client } = setup({ tracked: ["/braton"] });
  await mount(client);
  const needs = page.getByRole("list", { name: "Braton Prime needs" });
  await expect.element(needs.getByText("Braton Prime Blueprint")).toBeVisible();
  // Ferrite is covered (150 / 100): hidden under Missing, shown under All.
  expect(needs.getByText("Ferrite").query()).toBeNull();
  await page.getByText("All", { exact: true }).click();
  await expect.element(needs.getByText("Ferrite")).toBeVisible();
});

it("collapses an item's needs and stops tracking it", async () => {
  const { client, saved } = setup({ tracked: ["/braton", "/volt"] });
  await mount(client);
  const toggle = page.getByRole("button", { name: "What Braton Prime needs" });
  await expect.element(toggle).toHaveAttribute("aria-expanded", "true");
  await toggle.click();
  await expect.element(toggle).toHaveAttribute("aria-expanded", "false");
  await page.getByRole("button", { name: "Stop tracking Braton Prime" }).click();
  await expect.element(toggle).not.toBeInTheDocument();
  expect(saved().tracked).toEqual(["/volt"]);
});

it("opens the item window on a tracked item, a material and a favourite", async () => {
  const { client } = setup({ tracked: ["/braton"], favorites: ["/serration"] });
  const open = vi.fn();
  await render(
    <QueryClientProvider client={client}>
      <ItemLinksContext value={{ knows: (id) => id !== "/bp", open, openMarket: vi.fn() }}>
        <ModularWindow />
      </ItemLinksContext>
    </QueryClientProvider>,
  );
  await page.getByRole("button", { name: "Braton Prime", exact: true }).click();
  await page.getByText("All", { exact: true }).click();
  await page.getByRole("button", { name: "Ferrite", exact: true }).click();
  await page.getByRole("button", { name: "Serration", exact: true }).click();
  expect(open.mock.calls).toEqual([
    ["/braton", "crafting"],
    ["/ferrite", undefined],
    ["/serration", undefined],
  ]);
  // The catalogue does not know this part, so it is plain text.
  await expect.element(page.getByText("Braton Prime Blueprint")).toBeVisible();
  expect(page.getByRole("button", { name: "Braton Prime Blueprint" }).query()).toBeNull();
});

it("reorders favourites and sections, and saves the order", async () => {
  const { client, saved } = setup({ favorites: ["/ferrite", "/serration"] });
  await mount(client);
  await expect.element(page.getByText("150")).toBeVisible();
  await page.getByRole("button", { name: "Move Serration up" }).click();
  expect(saved().favorites).toEqual(["/serration", "/ferrite"]);
  await page.getByRole("button", { name: "Move Favorites section up" }).click();
  expect(saved().modularSectionOrder).toEqual(["favorites", "tracking", "timers", "fissures"]);
});

it("explains empty sections", async () => {
  const { client } = setup({});
  await mount(client);
  await expect.element(page.getByText("Star ☆ items in Foundry to track them.")).toBeVisible();
  await expect.element(page.getByText("Pin ☆ timers in the Timers tab to show them here.")).toBeVisible();
  await expect.element(page.getByText("Add fissure watches in the Timers tab.")).toBeVisible();
});
