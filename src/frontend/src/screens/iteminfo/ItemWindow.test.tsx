import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import "../../theme/index.css";
import { liveKeys } from "../../api/inventory";
import { MOD_COUNTS } from "../../dev/fixtures/inventory";
import { installMocks } from "../../dev/installMocks";
import { ItemWindowHost } from "../../dev/hosts";
import { closeItemInfo, openItemInfo } from "../../state/itemInfo";

async function renderWindow() {
  installMocks("");
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  // Mod ranks normally arrive by the inventory-update event.
  client.setQueryData(liveKeys.mods, MOD_COUNTS);
  return render(
    <QueryClientProvider client={client}>
      <ItemWindowHost />
    </QueryClientProvider>,
  );
}

const serration = { uniqueName: "/Mods/Serration", name: "Serration", imageName: null, category: "Mods" };
const dialog = (name: string) => page.getByRole("dialog", { name });

describe("Item window", () => {
  beforeEach(() => {
    localStorage.removeItem("hexdesk.itemWindow.tab");
  });
  afterEach(() => {
    closeItemInfo();
    clearMocks();
  });

  it("starts at the highest owned rank and follows the chosen rank", async () => {
    await renderWindow();
    openItemInfo(serration);
    const info = dialog("Serration");
    await expect.element(info.getByText("Uncommon · Primary mod")).toBeVisible();
    await expect.element(info.getByText("+165% Damage")).toBeVisible();
    await expect.element(info.getByText("Drain at rank 10")).toBeVisible();
    await userEvent.click(info.getByRole("button", { name: "Rank 5 ×1" }));
    await expect.element(info.getByText("+90% Damage")).toBeVisible();
    await expect.element(info.getByRole("slider", { name: "Rank" })).toHaveValue("5");
  });

  it("lists every drop in a table, best chance first", async () => {
    await renderWindow();
    openItemInfo(serration);
    await userEvent.click(dialog("Serration").getByRole("tab", { name: "Drops" }));
    const drops = page.getByRole("table", { name: "Where to get it" });
    await expect.element(drops.getByRole("columnheader", { name: "Source" })).toBeVisible();
    await expect.element(drops.getByRole("columnheader", { name: "Chance" })).toBeVisible();
    await expect.element(drops.getByRole("row").nth(1).getByRole("cell").first()).toHaveTextContent("Ceres/Hapke (Spy), Rotation C");
    // All six rows, no "Show all".
    await expect.element(drops.getByText("Scaldra Eradicator", { exact: false })).toBeInTheDocument();
    expect(drops.getByRole("row").all()).toHaveLength(7);
    await expect.element(page.getByRole("button", { name: /^Show all/ })).not.toBeInTheDocument();
  });

  it("shows a weapon's stats, damage and what crafting it takes", async () => {
    await renderWindow();
    openItemInfo({ uniqueName: "/Weapons/Soma", name: "Soma", imageName: null, category: "Primary" });
    const window = dialog("Soma");
    await expect.element(window.getByText("Rifle · Mastery rank 6")).toBeVisible();
    await expect.element(window.getByText("Not tradable")).toBeVisible();
    const stats = window.getByRole("region", { name: "Stats" });
    await expect.element(stats.getByText("Critical chance")).toBeVisible();
    await expect.element(stats.getByText("30%")).toBeVisible();
    await expect.element(window.getByRole("region", { name: "Damage" }).getByText("Slash")).toBeVisible();
    const components = window.getByRole("table", { name: "Components" });
    await expect.element(components.getByRole("button", { name: "Orokin Cell" })).toBeVisible();
    // A component without a catalogue entry still shows, by its path.
    await expect.element(components.getByText("SomaStock")).toBeVisible();
    await expect.element(window.getByText("12 hours")).toBeVisible();
    // Sections a weapon has no data for do not appear.
    await expect.element(window.getByRole("region", { name: "Abilities" })).not.toBeInTheDocument();
  });

  it("shows a warframe's stats, passive and abilities", async () => {
    await renderWindow();
    openItemInfo({ uniqueName: "/Frames/Rhino", name: "Rhino", imageName: null, category: "Warframes" });
    const window = dialog("Rhino");
    await expect.element(window.getByRole("region", { name: "Stats" }).getByText("Armor")).toBeVisible();
    const abilities = window.getByRole("region", { name: "Abilities" });
    await expect.element(abilities.getByText("Passive")).toBeVisible();
    await expect.element(abilities.getByText("Iron Skin")).toBeVisible();
    await expect.element(window.getByRole("region", { name: "Crafting" })).not.toBeInTheDocument();
  });

  it("has the same four tabs for every item and says when one is empty", async () => {
    await renderWindow();
    openItemInfo({ uniqueName: "/Weapons/Soma", name: "Soma", imageName: null, category: "Primary" });
    const window = dialog("Soma");
    const tabs = window.getByRole("tab");
    await expect.element(tabs.nth(0)).toHaveTextContent("Market");
    expect(tabs.all().map((t) => t.element().textContent)).toEqual(["Market", "Info", "Relics", "Drops"]);
    await userEvent.click(window.getByRole("tab", { name: "Market" }));
    await expect.element(window.getByText("Soma is not traded on warframe.market.")).toBeVisible();
    await userEvent.click(window.getByRole("tab", { name: "Relics" }));
    await expect.element(window.getByText("Soma does not drop from relics.")).toBeVisible();
    await userEvent.click(window.getByRole("tab", { name: "Drops" }));
    await expect.element(window.getByText("No drop locations are known for Soma.")).toBeVisible();
  });

  it("shows the first letter when an item has no image", async () => {
    await renderWindow();
    openItemInfo({ uniqueName: "/Frames/Rhino", name: "Rhino", imageName: null, category: "Warframes" });
    await expect.element(dialog("Rhino").getByText("R", { exact: true })).toBeInTheDocument();
  });

  it("shows the market at the rank chosen on Info", async () => {
    await renderWindow();
    openItemInfo(serration);
    const window = dialog("Serration");
    await userEvent.click(window.getByRole("button", { name: "Rank 5 ×1" }));
    await userEvent.click(window.getByRole("tab", { name: "Market" }));
    await expect.element(window.getByRole("spinbutton", { name: "Showing rank" })).toHaveValue(5);
  });

  it("opens on the tab used last", async () => {
    await renderWindow();
    openItemInfo(serration);
    await userEvent.click(dialog("Serration").getByRole("tab", { name: "Drops" }));
    closeItemInfo();
    openItemInfo(serration);
    await expect.element(dialog("Serration").getByRole("tab", { name: "Drops" })).toHaveAttribute("aria-selected", "true");
  });

  it("still offers the wiki for an item without details", async () => {
    await renderWindow();
    openItemInfo({ uniqueName: "/Weapons/Soma", name: "Soma", imageName: null, category: "Primary" });
    const window = dialog("Soma");
    await expect.element(window.getByRole("button", { name: "Wiki" })).toBeVisible();
    await expect.element(window.getByRole("heading", { name: "Stats" })).not.toBeInTheDocument();
  });
});
