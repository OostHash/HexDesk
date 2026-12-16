import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react";
import "../../theme/index.css";
import { currentMockSettings, resetMockSettings } from "../../dev/fixtures/settings";
import { relicList } from "../../dev/fixtures/relics";
import { installMocks } from "../../dev/installMocks";
import { ItemLinksProvider, ItemWindowHost } from "../../dev/hosts";
import { closeItemInfo, openItemInfo } from "../../state/itemInfo";

async function renderWindow() {
  installMocks("");
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <ItemLinksProvider>
        <ItemWindowHost />
      </ItemLinksProvider>
    </QueryClientProvider>,
  );
}

const serration = { uniqueName: "/Mods/Serration", name: "Serration", category: "Mods" };
const dialog = (name: string) => page.getByRole("dialog", { name });

describe("Item window", () => {
  beforeEach(() => {
    localStorage.removeItem("hexdesk.itemWindow.tab");
  });
  afterEach(async () => {
    closeItemInfo();
    // Unmount first: the window's listeners need the mocks to stop.
    await cleanup();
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

  it("opens a relic on its rewards, and a reward on its own window", async () => {
    await renderWindow();
    // The tab used last does not decide where a relic opens.
    localStorage.setItem("hexdesk.itemWindow.tab", "market");
    const relic = relicList.default(undefined)[0];
    if (!relic) throw new Error("fixture");
    openItemInfo({ uniqueName: relic.uniqueName, name: `${relic.fullName} Intact`, category: "Relics" });
    const window = dialog(`${relic.fullName} Intact`);
    await expect.element(window.getByRole("tab", { name: "Rewards" })).toHaveAttribute("aria-selected", "true");
    const rewards = window.getByRole("table", { name: `Rewards of ${relic.fullName}` });
    await expect.element(rewards.getByRole("columnheader", { name: "Radiant" })).toBeVisible();
    expect(rewards.getByRole("row").all()).toHaveLength(relic.rewards.length + 1);
    const first = rewards.getByRole("row").nth(1).getByRole("button");
    const name = first.element().textContent;
    await userEvent.click(first);
    await expect.element(page.getByRole("dialog", { name: name.replace(/^\d+X /, "") })).toBeVisible();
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
    openItemInfo({ uniqueName: "/Weapons/Soma", name: "Soma", category: "Primary" });
    const window = dialog("Soma");
    await expect.element(window.getByText("Rifle · Mastery rank 6")).toBeVisible();
    await expect.element(window.getByText("Not tradable")).toBeVisible();
    const stats = window.getByRole("region", { name: "Stats" });
    await expect.element(stats.getByText("Critical chance")).toBeVisible();
    await expect.element(stats.getByText("30%")).toBeVisible();
    await expect.element(window.getByRole("region", { name: "Damage" }).getByText("Slash")).toBeVisible();
    await userEvent.click(window.getByRole("tab", { name: "Crafting" }));
    await userEvent.click(window.getByRole("tab", { name: "Components" }));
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
    openItemInfo({ uniqueName: "/Frames/Rhino", name: "Rhino", category: "Warframes" });
    const window = dialog("Rhino");
    await expect.element(window.getByRole("region", { name: "Stats" }).getByText("Armor")).toBeVisible();
    const abilities = window.getByRole("region", { name: "Abilities" });
    await expect.element(abilities.getByText("Passive")).toBeVisible();
    await expect.element(abilities.getByText("Iron Skin")).toBeVisible();
    await expect.element(window.getByRole("tab", { name: "Crafting" })).not.toBeInTheDocument();
  });

  it("shows a resource's location, what it is used in and where it drops", async () => {
    await renderWindow();
    openItemInfo({ uniqueName: "/Res/Ferrite", name: "Ferrite", category: "Resources" });
    const window = dialog("Ferrite");
    await expect.element(window.getByRole("region", { name: "About" }).getByText("Alloy pellets used in Grineer manufacturing.")).toBeVisible();
    await expect.element(window.getByRole("region", { name: "Overview" }).getByText("Mercury, Earth, Neptune, and Void")).toBeVisible();
    // Its details do not say that it cannot be traded.
    await expect.element(window.getByText("Not tradable")).not.toBeInTheDocument();
    await expect.element(window.getByRole("tab", { name: "Crafting" })).not.toBeInTheDocument();
    const uses = window.getByRole("table", { name: "Used in" });
    await expect.element(uses.getByRole("row").nth(1).getByText("500", { exact: true })).toBeVisible();
    await userEvent.click(window.getByRole("tab", { name: "Drops" }));
    await expect
      .element(page.getByRole("table", { name: "Where to get it" }).getByText("Earth/E Prime (Extermination)", { exact: false }))
      .toBeVisible();
    await userEvent.click(window.getByRole("tab", { name: "Info" }));
    await userEvent.click(uses.getByRole("button", { name: "Soma" }));
    await expect.element(dialog("Soma").getByText("Rifle · Mastery rank 6")).toBeVisible();
  });

  it("leaves out what is not known of a resource", async () => {
    await renderWindow();
    openItemInfo({ uniqueName: "/Res/Unknown", name: "Unknown", category: "Resources" });
    const window = dialog("Unknown");
    await expect.element(window.getByRole("button", { name: "Wiki" })).toBeVisible();
    await expect.element(window.getByRole("button", { name: "warframe.market" })).not.toBeInTheDocument();
    await expect.element(window.getByRole("region", { name: "About" })).not.toBeInTheDocument();
    await expect.element(window.getByRole("table", { name: "Used in" })).not.toBeInTheDocument();
  });

  it("shows only the tabs the item has something for", async () => {
    await renderWindow();
    openItemInfo({ uniqueName: "/Weapons/Soma", name: "Soma", category: "Primary" });
    const tabs = (name: string) =>
      dialog(name)
        .getByRole("tab")
        .all()
        .map((t) => t.element().textContent);
    await expect.element(dialog("Soma").getByRole("tab", { name: "Info" })).toBeVisible();
    expect(tabs("Soma")).toEqual(["Info", "Crafting"]);
    openItemInfo({ uniqueName: "/Res/Ferrite", name: "Ferrite", category: "Resources" });
    await expect.element(dialog("Ferrite").getByRole("tab", { name: "Drops" })).toBeVisible();
    expect(tabs("Ferrite")).toEqual(["Info", "Drops"]);
  });

  it("falls back to Info without forgetting the tab used last", async () => {
    await renderWindow();
    openItemInfo(serration);
    await userEvent.click(dialog("Serration").getByRole("tab", { name: "Drops" }));
    openItemInfo({ uniqueName: "/Weapons/Soma", name: "Soma", category: "Primary" });
    await expect.element(dialog("Soma").getByRole("tab", { name: "Info" })).toHaveAttribute("aria-selected", "true");
    openItemInfo(serration);
    await expect.element(dialog("Serration").getByRole("tab", { name: "Drops" })).toHaveAttribute("aria-selected", "true");
  });

  it("says when nothing is known about an item", async () => {
    await renderWindow();
    openItemInfo({ uniqueName: "/Res/Unknown", name: "Unknown", category: "Resources" });
    await expect.element(dialog("Unknown").getByText("Nothing more is known about this item.")).toBeVisible();
    await expect.element(dialog("Unknown").getByRole("tab")).not.toBeInTheDocument();
  });

  it("shows the first letter when an item has no image", async () => {
    await renderWindow();
    openItemInfo({ uniqueName: "/Frames/Rhino", name: "Rhino", category: "Warframes" });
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

  it("shows Credits under the chosen name and saves the choice", async () => {
    resetMockSettings();
    await renderWindow();
    openItemInfo({ uniqueName: "/_currency/Credits", name: "Credits", category: "Miscellaneous" });
    const choice = dialog("Credits").getByRole("combobox", { name: "Show as" });
    await expect.element(choice).toHaveValue("credits");
    await choice.selectOptions("Bits");
    await expect.element(dialog("Bits").getByRole("combobox", { name: "Show as" })).toHaveValue("bits");
    await expect.poll(() => currentMockSettings().creditsStyle).toBe("bits");
    resetMockSettings();
  });

  it("offers no other name for other items", async () => {
    await renderWindow();
    openItemInfo(serration);
    await expect.element(dialog("Serration").getByRole("button", { name: "Wiki" })).toBeVisible();
    await expect.element(page.getByRole("combobox", { name: "Show as" })).not.toBeInTheDocument();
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
    openItemInfo({ uniqueName: "/Weapons/Soma", name: "Soma", category: "Primary" });
    const window = dialog("Soma");
    await expect.element(window.getByRole("button", { name: "Wiki" })).toBeVisible();
    await expect.element(window.getByRole("heading", { name: "Stats" })).not.toBeInTheDocument();
  });
});
