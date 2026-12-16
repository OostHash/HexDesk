import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render, renderHook } from "vitest-browser-react";
import "../../theme/index.css";
import { resetMockSettings } from "../../dev/fixtures/settings";
import { installMocks } from "../../dev/installMocks";
import { closeItemWindow, useItemWindow } from "../../state/itemWindow";
import { currentScreen } from "../../state/history";
import { clearVendorFocus } from "../../state/navigation";
import { TimersScreen } from "./TimersScreen";

async function renderScreen(search = "") {
  installMocks(search);
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <TimersScreen />
    </QueryClientProvider>,
  );
}

const openTab = (name: "World" | "Fissures" | "Daily & Weekly" | "Duviri" | "Nightwave" | "Invasions" | "Events") =>
  userEvent.click(page.getByRole("tab", { name, exact: true }));

const savedSettings = () => JSON.parse(sessionStorage.getItem("ff-mock-settings") ?? "{}") as Record<string, unknown>;

describe("TimersScreen", () => {
  beforeEach(() => {
    resetMockSettings();
  });
  afterEach(() => {
    clearMocks();
  });

  it("opens on World and shows each section in its own tab", async () => {
    const screen = await renderScreen();
    await expect.element(screen.getByRole("tab", { name: "World", exact: true })).toHaveAttribute("aria-selected", "true");
    await expect.element(screen.getByText("Cetus", { exact: true })).toBeVisible();

    const sections = {
      World: ["Cetus", "Orb Vallis", "Cambion Drift", "Zariman", "Cavia", "Hex"],
      Fissures: ["Void Fissures"],
      "Daily & Weekly": ["Today", "This week"],
      Duviri: ["Duviri Spiral", "The Circuit"],
      Nightwave: ["Season 12"],
      Invasions: ["Jupiter", "Pluto"],
      Events: ["Events", "Arbitration", "Gift From The Lotus", "Alerts (1)"],
    } as const;
    for (const tab of Object.keys(sections) as (keyof typeof sections)[]) {
      await openTab(tab);
      for (const title of sections[tab]) {
        await expect.element(screen.getByRole("heading", { name: title, exact: true })).toBeVisible();
      }
      expect(screen.getByRole("heading", { level: 2 }).elements()).toHaveLength(sections[tab].length);
    }
  });

  it("moves between the tabs with the arrow keys", async () => {
    const screen = await renderScreen();
    await openTab("World");
    await userEvent.keyboard("{ArrowRight}");
    await expect.element(screen.getByRole("heading", { name: "Void Fissures" })).toBeVisible();
  });

  it("shows the cycle and the bounties of a location on one card, each with a pin", async () => {
    const screen = await renderScreen();
    const card = (name: string) => screen.getByRole("listitem").filter({ has: page.getByRole("heading", { name, exact: true }) });
    const cetus = card("Cetus");
    await expect.element(cetus.getByText("until Night")).toBeVisible();
    await expect.element(cetus.getByText("5 bounties")).toBeVisible();
    await expect.element(cetus.getByRole("button", { name: "Unpin Cetus" })).toBeVisible();
    await expect.element(cetus.getByRole("button", { name: "Pin Cetus Bounties to the modular window" })).toBeVisible();

    await expect.element(card("Cambion Drift").getByText("Fass", { exact: true })).toBeVisible();
    await expect.element(card("Cambion Drift").getByText("until Vome")).toBeVisible();

    // The worldstate lists no bounties for Cavia, only when they reset.
    await expect.element(card("Cavia").getByText("Bounties", { exact: true })).toBeVisible();
    await userEvent.click(card("Cavia").getByRole("button", { name: "Pin Cavia Bounties to the modular window" }));
    expect(savedSettings().timerFavorites).toEqual(["cetus-cycle", "duviri-spiral", "bounty-cavia"]);
  });

  it("shows the rotation of a location only when it is known", async () => {
    const screen = await renderScreen();
    const card = (name: string) => screen.getByRole("listitem").filter({ has: page.getByRole("heading", { name, exact: true }) });
    await expect.element(card("Cetus").getByText("Rotation B")).toBeVisible();
    await expect.element(card("Cambion Drift").getByText("Mixed rotations")).toBeVisible();
    await expect.element(card("Orb Vallis").getByText("1 bounty")).toBeVisible();
    await expect.element(card("Orb Vallis").getByText(/rotation/i)).not.toBeInTheDocument();
  });

  it("lists the bounties of a location with their levels, rotation and pay", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("button", { name: "Cetus", exact: true }));
    const bounty = (name: string) => screen.getByRole("region", { name: "Bounties" }).getByRole("listitem").filter({ hasText: name });
    for (const text of ["Level 20–40 · Mastery Rank 2", "2,900 standing in 4 stages", "Rotation B"]) {
      await expect.element(bounty("Assassinate the Commander").getByText(text)).toBeVisible();
    }
    await expect.element(bounty("Find the Hidden Artifact").getByText("Steel Path")).toBeVisible();
    await expect.element(bounty("Bring Them Home").getByText("Narmer")).toBeVisible();

    await userEvent.click(screen.getByRole("button", { name: "All locations" }));
    await userEvent.click(screen.getByRole("button", { name: "Cambion Drift", exact: true }));
    await expect.element(bounty("Arcana Isolation Vault").getByText("10 Mother Tokens in 4 stages")).toBeVisible();
  });

  it("lists the mission bounties with their task, mission and ally", async () => {
    const screen = await renderScreen();
    const card = (name: string) => screen.getByRole("listitem").filter({ has: page.getByRole("heading", { name, exact: true }) });
    await expect.element(card("Zariman").getByText("Corpus")).toBeVisible();
    await expect.element(card("Zariman").getByText("2 bounties")).toBeVisible();

    await userEvent.click(screen.getByRole("button", { name: "Zariman", exact: true }));
    const bounty = (name: string) => screen.getByRole("region", { name: "Bounties" }).getByRole("listitem").filter({ hasText: name });
    for (const text of ["Kill 200 Enemies", "Everview Arc (Zariman) · Void Flood", "Level 90–95"]) {
      await expect.element(bounty("Repel the Corpus").getByText(text)).toBeVisible();
    }
    await expect.element(bounty("Repel the Corpus").getByText("1 missing reward")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Repel the Corpus" }));
    const rewards = screen.getByRole("list", { name: "Rewards", exact: true });
    await expect.element(rewards.getByText("3,000 Endo")).toBeVisible();
    await expect.element(rewards.getByText("11.36%")).toBeVisible();
    // One with unknown names does not hide the others.
    await expect.element(bounty("Zariman New Thing").getByText("SolNode999")).toBeVisible();

    await userEvent.click(screen.getByRole("button", { name: "All locations" }));
    await userEvent.click(screen.getByRole("button", { name: "Hex", exact: true }));
    await expect.element(bounty("From On High").getByText("With Arthur")).toBeVisible();
  });

  it("keeps the reset time, without a count, when the bounty cycle is not known", async () => {
    const screen = await renderScreen();
    const card = screen.getByRole("listitem").filter({ has: page.getByRole("heading", { name: "Cavia", exact: true }) });
    await expect.element(card.getByText("Bounties", { exact: true })).toBeVisible();
    await expect.element(card.getByText(/^1h \d+m \d+s$/)).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Cavia", exact: true }));
    await expect.element(screen.getByText("Cavia Bounties")).toBeVisible();
    await expect.element(screen.getByRole("region", { name: "Bounties" })).not.toBeInTheDocument();
  });

  it("opens the rewards of a bounty per stage, and the item window of a reward", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("button", { name: "Cetus", exact: true }));
    const toggle = screen.getByRole("button", { name: "Sabotage Bounty" });
    await expect.element(toggle).toHaveAttribute("aria-expanded", "false");
    await userEvent.click(toggle);
    const stage = (name: string) => screen.getByRole("list", { name, exact: true });
    await expect.element(stage("Stage 1").getByText("100 Oxium")).toBeVisible();
    await expect.element(stage("Stage 2").getByText("7.52%")).toBeVisible();
    // The catalogue does not list this one, so there is nothing to open.
    await expect.element(stage("Stage 3 (final)").getByText("Garuda Systems Blueprint")).toBeVisible();
    await expect.element(screen.getByRole("button", { name: "Garuda Systems Blueprint" })).not.toBeInTheDocument();

    const shown = renderHook(() => useItemWindow());
    await userEvent.click(stage("Stage 3 (final)").getByRole("button", { name: "Gara Chassis Blueprint" }));
    expect((await shown).result.current?.item).toMatchObject({ uniqueName: "/Blueprints/GaraChassis", name: "Gara Chassis Blueprint" });
    closeItemWindow();
  });

  it("marks the rewards the player misses on the reward, the bounty and the location", async () => {
    const screen = await renderScreen();
    const card = (name: string) => screen.getByRole("listitem").filter({ has: page.getByRole("heading", { name, exact: true }) });
    await expect.element(card("Cetus").getByText("2 missing rewards")).toBeVisible();
    await expect.element(card("Cambion Drift").getByText(/missing/)).not.toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Cetus", exact: true }));
    await expect.element(screen.getByText("2 missing rewards")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Sabotage Bounty" }));
    const reward = (name: string) => screen.getByRole("list", { name: "Stage 3 (final)" }).getByRole("listitem").filter({ hasText: name });
    await expect.element(reward("Gara Chassis Blueprint").getByText("Missing")).toBeVisible();
    await expect.element(screen.getByRole("list", { name: "Stage 1" }).getByText("Missing")).not.toBeInTheDocument();
  });

  it("lists a bounty without a known reward table, without rewards", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("button", { name: "Cetus", exact: true }));
    await expect.element(screen.getByText("Bring Them Home")).toBeVisible();
    await expect.element(screen.getByRole("button", { name: "Bring Them Home" })).not.toBeInTheDocument();
  });

  it("opens the details of a location and goes back, with the focus on the button that was used", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("button", { name: "Orb Vallis", exact: true }));
    const details = screen.getByRole("region", { name: "Orb Vallis" });
    await expect.element(details.getByText("until Warm")).toBeVisible();
    await expect.element(details.getByText("Vallis Bounties")).toBeVisible();
    const back = screen.getByRole("button", { name: "All locations" });
    await expect.element(back).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    await expect.element(screen.getByRole("button", { name: "Orb Vallis", exact: true })).toHaveFocus();
  });

  it("shows the mood of Duviri with the moods to come and The Circuit in its own tab", async () => {
    const screen = await renderScreen();
    await expect.element(screen.getByRole("button", { name: "Duviri", exact: true })).not.toBeInTheDocument();
    await openTab("Duviri");
    const spiral = screen.getByRole("region", { name: "Duviri Spiral" });
    await expect.element(spiral.getByText("until Fear")).toBeVisible();
    await expect.element(spiral.getByText(/^Changes \d{2}:\d{2}$/)).toBeVisible();
    const moods = screen.getByRole("list", { name: "Upcoming moods" }).getByRole("listitem");
    await expect.element(moods.first()).toBeVisible();
    expect(moods.elements().map((row) => /^(Joy|Anger|Envy|Sorrow|Fear)/.exec(row.textContent)?.[0])).toEqual(["Fear", "Joy", "Anger", "Envy"]);
    await expect.element(moods.first().getByText(/^\d{2}:\d{2}$/)).toBeVisible();

    const circuit = screen.getByRole("region", { name: "The Circuit" });
    await expect.element(circuit.getByRole("region", { name: "Normal", exact: true })).toBeVisible();
    await userEvent.click(circuit.getByRole("button", { name: "Pin The Circuit to the modular window" }));
    expect(savedSettings().timerFavorites).toEqual(["cetus-cycle", "duviri-spiral", "circuit"]);
    await expect.element(spiral.getByRole("button", { name: "Unpin Duviri Spiral" })).toBeVisible();

    // Neither is in the other tabs any more.
    await openTab("Daily & Weekly");
    await expect.element(screen.getByRole("button", { name: "The Circuit", exact: true })).not.toBeInTheDocument();
  });

  it("lists the tiers of The Circuit with their progress, rewards and what is missing", async () => {
    const screen = await renderScreen();
    await openTab("Duviri");
    const normal = screen.getByRole("region", { name: "Normal", exact: true });
    await expect.element(normal.getByText("Trinity · Missing")).toBeVisible();
    await expect.element(normal.getByText("Excalibur", { exact: true })).toBeVisible();

    const tiers = normal.getByRole("list", { name: "Normal tiers" });
    await expect.element(tiers.getByText("1,950")).toBeVisible();
    await expect.element(tiers.getByText("+900")).toBeVisible();
    // Nothing says which augment mod it is, so there is nothing to open.
    await expect.element(tiers.getByText("Augment mod")).toBeVisible();
    await expect.element(tiers.getByRole("button", { name: /Augment mod/ })).not.toBeInTheDocument();

    await userEvent.click(tiers.getByRole("button", { name: /^Tier 1 Random reward/ }));
    const random = screen.getByRole("list", { name: /^Tier 1 Random reward/ }).getByRole("listitem");
    await expect.element(random.filter({ hasText: "Arcane Ice" }).getByText("0.67%")).toBeVisible();
    await expect.element(random.filter({ hasText: "Arcane Ice" }).getByText("Missing")).toBeVisible();

    await userEvent.click(tiers.getByRole("button", { name: /^Tier 2 Neuroptics/ }));
    const parts = screen.getByRole("list", { name: /^Tier 2 Neuroptics/ });
    await expect.element(parts.getByText("Trinity Neuroptics Blueprint")).toBeVisible();
    await expect.element(parts.getByText(/%$/)).not.toBeInTheDocument();
    // Without a choice for this week there is no progress.
    await expect.element(normal.getByRole("progressbar")).not.toBeInTheDocument();
    await expect.element(normal.getByText("Reached")).not.toBeInTheDocument();
  });

  it("shows what the player gets in The Circuit and how far they are", async () => {
    const screen = await renderScreen();
    await openTab("Duviri");
    const track = screen.getByRole("region", { name: "Steel Path", exact: true });
    await expect.element(track.getByText("Braton · Chosen")).toBeVisible();
    await expect.element(track.getByText("Lato", { exact: true })).toBeVisible();
    await expect.element(track.getByRole("progressbar", { name: "Steel Path progress" })).toHaveAttribute("value", "1200");
    await expect.element(track.getByText("1,200 / 1,335 to tier 4")).toBeVisible();

    const tiers = track.getByRole("list", { name: "Steel Path tiers" }).getByRole("listitem");
    const reached = tiers.filter({ hasText: "Reached" });
    expect(reached.elements()).toHaveLength(2);
    await expect.element(reached.filter({ hasText: "Arcane Intention" }).getByText("Missing")).toBeVisible();
    await expect.element(tiers.filter({ hasText: "400 Endo" }).getByText("1,335")).toBeVisible();
    // The tier that repeats still lists what is possible.
    await expect.element(tiers.filter({ hasText: "+1,400" }).getByRole("button", { name: /^Tier 11\+ Random reward/ })).toBeVisible();

    const shown = renderHook(() => useItemWindow());
    await userEvent.click(tiers.getByRole("button", { name: "Arcane Intention" }));
    expect((await shown).result.current?.item?.uniqueName).toBe("/Arcanes/Intention");
    closeItemWindow();
  });

  it("keeps the details open in another tab and leaves the focus on the tab bar", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("button", { name: "Hex", exact: true }));
    await openTab("Fissures");
    await userEvent.keyboard("{ArrowLeft}");
    await expect.element(screen.getByRole("button", { name: "All locations" })).toBeVisible();
    await expect.element(screen.getByRole("tab", { name: "World", exact: true })).toHaveFocus();
  });

  it("groups the activities under the reset they follow", async () => {
    const screen = await renderScreen();
    await openTab("Daily & Weekly");
    const today = screen.getByRole("region", { name: "Today" });
    const week = screen.getByRole("region", { name: "This week" });
    await expect.element(today.getByRole("button", { name: "Sortie", exact: true })).toBeVisible();
    for (const name of ["Archon Hunt", "Deep Archimedea", "Temporal Archimedea", "1999 Calendar", "Kahl / Break Narmer"]) {
      await expect.element(week.getByText(name, { exact: true })).toBeVisible();
    }
  });

  it("shows a countdown on a weekly tile only when it differs from the heading", async () => {
    const screen = await renderScreen();
    await openTab("Daily & Weekly");
    const week = screen.getByRole("region", { name: "This week" });
    const countdown = (name: string) =>
      week
        .getByRole("listitem")
        .filter({ hasText: name })
        .getByText(/^\d+d \d+h \d+m$/);
    await expect.element(week.getByText(/^2d \d+h \d+m$/)).toBeVisible();
    await expect.element(countdown("Archon Hunt")).not.toBeInTheDocument();
    await expect.element(countdown("Deep Archimedea")).not.toBeInTheDocument();
  });

  it("lists the daily and weekly Nightwave challenges with their task and standing in its own tab", async () => {
    const screen = await renderScreen();
    await openTab("Daily & Weekly");
    await expect.element(screen.getByRole("region", { name: "This week" }).getByText("Nightwave", { exact: true })).not.toBeInTheDocument();
    await openTab("Nightwave");
    await expect.element(screen.getByText("Rank 12")).toBeVisible();
    await expect.element(screen.getByText("· 4,500 standing")).toBeVisible();
    await expect.element(screen.getByText(/scanned 10m ago/)).toBeVisible();
    await expect.element(screen.getByRole("region", { name: "Season 12" }).getByText(/^Ends \w{3} \d{2}:\d{2}$/)).toBeVisible();
    const daily = screen.getByRole("list", { name: "Daily Nightwave challenges" }).getByRole("listitem");
    await expect.element(daily.filter({ hasText: "Energizing" }).getByText("Pick up 20 Energy Orbs.")).toBeVisible();
    await expect.element(daily.filter({ hasText: "Energizing" }).getByText("1,000 standing")).toBeVisible();
    // A daily challenge stays for three days, so only the oldest ends with the next reset.
    await expect.element(daily.filter({ hasText: "Energizing" }).getByText(/^1d \d+h \d+m$/)).toBeVisible();
    await expect.element(daily.filter({ hasText: "Artist" }).getByText(/\d+h/)).not.toBeInTheDocument();

    const weekly = screen.getByRole("list", { name: "Weekly Nightwave challenges" }).getByRole("listitem");
    expect(weekly.elements()).toHaveLength(4);
    await expect.element(weekly.filter({ hasText: "Speedster" }).getByText("Elite")).toBeVisible();
    await expect.element(weekly.filter({ hasText: "Fast Capture" })).toBeVisible();
    await expect.element(weekly.filter({ hasText: "Fast Capture" }).getByText(/standing/)).not.toBeInTheDocument();
    // How far the player is, from the scan.
    await expect.element(daily.filter({ hasText: "Energizing" }).getByText("Done")).toBeVisible();
    await expect.element(daily.filter({ hasText: "Artist" }).getByText("Done")).not.toBeInTheDocument();
    await expect.element(weekly.filter({ hasText: "Rifle Offense" }).getByText("116 / 150")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Pin Nightwave to the modular window" }));
    expect(savedSettings().timerFavorites).toEqual(["cetus-cycle", "duviri-spiral", "nightwave"]);

    await userEvent.click(screen.getByRole("button", { name: "Nightwave shop" }));
    expect(currentScreen()).toBe("inventory");
    clearVendorFocus();
  });

  it("keeps the tabs on one line in a narrow window, with the chosen one and the news in view", async () => {
    await page.viewport(480, 600);
    try {
      const screen = await renderScreen();
      const list = screen.getByRole("tablist", { name: "Timers" }).element();
      const within = (element: Element) => {
        const box = element.getBoundingClientRect();
        const area = list.getBoundingClientRect();
        return box.left >= area.left - 1 && box.right <= area.right + 1 && box.height <= area.height;
      };
      const events = screen.getByRole("tab", { name: "Events" });
      expect(within(events.element())).toBe(false);
      await openTab("Events");
      await expect.element(events).toHaveAttribute("aria-selected", "true");
      await expect.poll(() => within(events.element())).toBe(true);
      const news = screen.getByRole("button", { name: /^News/ }).element().getBoundingClientRect();
      expect(news.right).toBeLessThanOrEqual(480);
      expect(news.left).toBeGreaterThanOrEqual(list.getBoundingClientRect().right);
    } finally {
      await page.viewport(414, 896);
    }
  });

  it("opens an Archimedea to its missions, conditions and rewards", async () => {
    const screen = await renderScreen();
    await openTab("Daily & Weekly");
    await expect.element(screen.getByText("Legacyte Harvest", { exact: true })).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Deep Archimedea", exact: true }));
    const missions = screen.getByRole("list", { name: "Deep Archimedea missions" }).element();
    expect(missions.children).toHaveLength(3);
    await expect.element(screen.getByRole("list", { name: "Defense deviation" }).getByText("What Eroding Senses does.")).toBeVisible();
    const risks = screen.getByRole("list", { name: "Defense risks" }).getByRole("listitem");
    await expect.element(risks.filter({ hasText: "Commanding Culverins" }).getByText("Elite")).toBeVisible();
    await expect.element(risks.filter({ hasText: "Fortified Foes" }).getByText("Elite")).not.toBeInTheDocument();
    const modifiers = screen.getByRole("list", { name: "Personal modifiers" }).getByRole("listitem");
    await expect.element(modifiers.filter({ hasText: "Undersupplied" }).getByText("Max ammo on all weapons reduced by 75%")).toBeVisible();
    for (const name of ["Silver rewards", "Gold rewards", "Legendary rewards"]) {
      await expect.element(screen.getByRole("list", { name })).toBeVisible();
    }
    await expect.element(screen.getByRole("list", { name: "Silver rewards" }).getByText("Missing")).toBeVisible();
  });

  it("opens the 1999 calendar to its days with what each holds", async () => {
    const screen = await renderScreen();
    await openTab("Daily & Weekly");
    await expect.element(screen.getByText("1 challenge · 1 upgrade · 1 reward")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "1999 Calendar", exact: true }));
    const days = screen.getByRole("list", { name: "Winter days" });
    expect(days.element().children).toHaveLength(3);
    await expect.element(screen.getByRole("list", { name: "Day 3 challenge" }).getByText("Destroy 75 Containers")).toBeVisible();
    expect(screen.getByRole("list", { name: "Day 4 upgrades" }).getByRole("listitem").elements()).toHaveLength(2);
    const rewards = screen.getByRole("list", { name: "Day 13" });
    await expect.element(rewards.getByRole("button", { name: "Crimson Archon Shard" })).toBeVisible();
    // A pack the catalogue does not list has nothing to open.
    await expect.element(rewards.getByText("Arcane Enhancements")).toBeVisible();
    await expect.element(rewards.getByRole("button", { name: "Arcane Enhancements" })).not.toBeInTheDocument();
  });

  it("opens The Descendia to the mission type of each floor and its rewards", async () => {
    const screen = await renderScreen();
    await openTab("Daily & Weekly");
    await expect.element(screen.getByText("4 floors")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "The Descendia", exact: true }));
    const floors = screen.getByRole("list", { name: "The Descendia floors" }).getByRole("listitem");
    expect(floors.elements()).toHaveLength(4);
    await expect.element(floors.filter({ hasText: "Pressure Gauge" }).getByText("3", { exact: true })).toBeVisible();
    // The heading holds the time left and the pin, so there is no tile of its own.
    await expect.element(screen.getByRole("button", { name: "Pin The Descendia to the modular window" })).toBeVisible();
    await expect.element(screen.getByText("Weekly", { exact: true })).not.toBeInTheDocument();

    const roathe = screen.getByRole("list", { name: "Roathe" }).getByRole("listitem");
    await expect.element(roathe.filter({ hasText: "Uriel Systems Blueprint" }).getByText("Missing")).toBeVisible();
    await expect.element(roathe.filter({ hasText: "Uriel Systems Blueprint" }).getByText("12.5%")).toBeVisible();
    await expect.element(screen.getByRole("list", { name: "Steel Essence (Steel Path)" }).getByText("25 Steel Essence")).toBeVisible();
  });

  it("opens the Steel Path Incursions of today with their node and faction", async () => {
    const screen = await renderScreen();
    await openTab("Daily & Weekly");
    const today = screen.getByRole("region", { name: "Today" });
    await expect.element(today.getByText("Excavation · SolNode999")).toBeVisible();
    await userEvent.click(today.getByRole("button", { name: "Steel Path Incursions", exact: true }));
    const missions = screen.getByRole("list", { name: "Steel Path Incursions missions" }).getByRole("listitem");
    expect(missions.elements()).toHaveLength(2);
    await expect.element(missions.filter({ hasText: "Everest (Earth)" }).getByText("Grineer")).toBeVisible();
    // A node the names lack is shown by its id.
    await expect.element(missions.filter({ hasText: "SolNode999" })).toBeVisible();
  });

  it("opens the Archon Hunt with its missions, shard and rewards", async () => {
    const screen = await renderScreen();
    await openTab("Daily & Weekly");
    await expect.element(screen.getByText("Exterminate · Mobile Defense · Assassination")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Archon Hunt", exact: true }));
    const missions = screen.getByRole("list", { name: "Archon Hunt missions" }).getByRole("listitem");
    await expect.element(missions.filter({ hasText: "Mobile Defense" }).getByText("Tolstoj (Mercury)")).toBeVisible();
    const shards = screen.getByRole("list", { name: "One Archon Shard" });
    expect(shards.getByRole("listitem").elements()).toHaveLength(2);
    // The data has no chance for the shards.
    await expect.element(shards.getByText(/%$/)).not.toBeInTheDocument();
    await expect.element(screen.getByRole("list", { name: "Possible rewards" }).getByText("12%")).toBeVisible();
  });

  it("shows the local time of each reset, with the weekday for the weekly one", async () => {
    const screen = await renderScreen();
    await openTab("Daily & Weekly");
    await expect.element(screen.getByRole("region", { name: "Today" }).getByText(/^Resets \d{2}:\d{2}$/)).toBeVisible();
    await expect.element(screen.getByRole("region", { name: "This week" }).getByText(/^Resets \w{3} \d{2}:\d{2}$/)).toBeVisible();
  });

  it("pins the resets from their heading", async () => {
    const screen = await renderScreen();
    await openTab("Daily & Weekly");
    await userEvent.click(screen.getByRole("button", { name: "Pin Daily Reset to the modular window" }));
    await userEvent.click(screen.getByRole("button", { name: "Pin Weekly Reset to the modular window" }));
    await expect.element(screen.getByRole("button", { name: "Unpin Weekly Reset" })).toHaveAttribute("aria-pressed", "true");
    expect(savedSettings().timerFavorites).toEqual(["cetus-cycle", "duviri-spiral", "daily-reset", "weekly-reset"]);
  });

  it("shows hostile news as text and does not open its link", async () => {
    const message = '<img src="x" onerror="alert(1)"><b>News</b>';
    const calls: string[] = [];
    mockWindows("main");
    mockIPC(
      (cmd) => {
        calls.push(cmd);
        if (cmd === "fetch_worldstate") {
          return { news: [{ message, link: "javascript:alert(1)", date: 0, stream: false, primeAccess: false, update: false }] };
        }
        return cmd === "load_settings" ? "{}" : null;
      },
      { shouldMockEvents: true },
    );
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const screen = await render(
      <QueryClientProvider client={client}>
        <TimersScreen />
      </QueryClientProvider>,
    );
    await userEvent.click(screen.getByRole("button", { name: "News" }));
    await expect.element(screen.getByText(message, { exact: true })).toBeVisible();
    expect(screen.container.querySelector("img[src='x']")).toBeNull();
    await userEvent.click(screen.getByRole("list", { name: "News" }).getByRole("button"));
    await expect.poll(() => calls).toContain("log_refused_link");
    expect(calls).not.toContain("plugin:opener|open_url");
  });

  it("counts unseen news until the list is opened", async () => {
    const screen = await renderScreen();
    const news = screen.getByRole("button", { name: /^News/ });
    await expect.element(news).toHaveAccessibleName("News 2 new");
    await userEvent.click(news);
    await expect.element(screen.getByRole("list", { name: "News" }).getByText("Devstream 200 this Friday")).toBeVisible();
    await expect.element(news).toHaveAccessibleName("News");
    expect(savedSettings().newsSeen).toBe(Date.parse("2026-11-10T16:00:00Z"));
  });

  it("counts only the news after the last seen item", async () => {
    sessionStorage.setItem("ff-mock-settings", JSON.stringify({ newsSeen: Date.parse("2026-11-08T16:00:00Z") }));
    const screen = await renderScreen();
    await expect.element(screen.getByRole("button", { name: /^News/ })).toHaveAccessibleName("News 1 new");
  });

  it("shows the saved duviri-cycle favourite as pinned (old id migrated)", async () => {
    const screen = await renderScreen();
    await openTab("Duviri");
    await expect.element(screen.getByRole("button", { name: "Unpin Duviri Spiral" })).toHaveAttribute("aria-pressed", "true");
  });

  it("pins a timer and saves it to settings", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("button", { name: "Pin Orb Vallis to the modular window" }));
    await expect.element(screen.getByRole("button", { name: "Unpin Orb Vallis" })).toHaveAttribute("aria-pressed", "true");
    expect(savedSettings().timerFavorites).toEqual(["cetus-cycle", "duviri-spiral", "vallis-cycle"]);
  });

  it("opens the sortie in place of the cards and returns the focus to its card", async () => {
    const screen = await renderScreen();
    await openTab("Daily & Weekly");
    const sortie = screen.getByRole("button", { name: "Sortie", exact: true });
    await userEvent.click(sortie);
    const back = screen.getByRole("button", { name: "All activities" });
    await expect.element(back).toHaveFocus();
    await expect.element(screen.getByRole("button", { name: "Archon Hunt", exact: true })).not.toBeInTheDocument();
    const missions = screen.getByRole("list", { name: "Sortie missions" }).getByRole("listitem");
    await expect.element(missions.filter({ hasText: "Spy" }).getByText("Eximus Stronghold")).toBeVisible();
    const rewards = screen.getByRole("list", { name: "Possible rewards" }).getByRole("listitem");
    await expect.element(rewards.filter({ hasText: "4,000 Endo" }).getByText("12%")).toBeVisible();

    await openTab("World");
    await openTab("Daily & Weekly");
    await expect.element(back).toBeVisible();
    await userEvent.click(back);
    await expect.element(sortie).toHaveFocus();
  });

  it("marks owned items in Baro's inventory", async () => {
    const screen = await renderScreen();
    await openTab("Events");
    await userEvent.click(screen.getByRole("button", { name: "Baro Ki'Teer", exact: true }));
    const list = screen.getByRole("list", { name: "Baro Ki'Teer inventory" });
    await expect.element(list.getByRole("listitem").filter({ hasText: "Primed Continuity" }).getByText("Owned")).toBeVisible();
  });

  it("lists the invasions per planet with both shares and opens to the nodes", async () => {
    const screen = await renderScreen();
    await openTab("Invasions");
    await expect.element(screen.getByRole("progressbar", { name: "Infested share of Jupiter" })).toHaveAttribute("value", "72.5");
    await expect.element(screen.getByText("Infested 72.5%")).toBeVisible();
    await expect.element(screen.getByText("27.5% Corpus")).toBeVisible();
    await expect.element(screen.getByText("2 nodes")).toBeVisible();
    await expect.element(screen.getByText("Thebe (Jupiter)")).not.toBeInTheDocument();

    const jupiter = screen.getByRole("button", { name: "Jupiter" });
    await userEvent.click(jupiter);
    const nodes = screen.getByRole("list", { name: "Jupiter nodes" }).getByRole("listitem");
    expect(nodes.elements()).toHaveLength(2);
    await expect.element(nodes.filter({ hasText: "Thebe" }).getByText("Infested 90.0%")).toBeVisible();
    await expect.element(nodes.filter({ hasText: "Thebe" }).getByText("3 Fieldron")).toBeVisible();
    // Only a name that differs from the planet's is repeated.
    await expect.element(nodes.filter({ hasText: "Themisto" }).getByText("Phorid Manifestation")).toBeVisible();
    await expect.element(nodes.filter({ hasText: "Thebe" }).getByText("Infested Outbreak")).not.toBeInTheDocument();

    // A side nobody can fight for has no rewards.
    await expect.element(nodes.filter({ hasText: "Thebe" }).getByText("Infested", { exact: true })).not.toBeInTheDocument();

    await expect.element(screen.getByText("1 missing reward")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Pluto" }));
    const cerberus = screen.getByRole("list", { name: "Pluto nodes" }).getByRole("listitem");
    await expect.element(cerberus.getByText("Missing", { exact: true })).toBeVisible();
    const shown = renderHook(() => useItemWindow());
    await userEvent.click(cerberus.getByRole("button", { name: "Karak Wraith Stock" }));
    expect((await shown).result.current?.item?.uniqueName).toBe("/Parts/KarakWraithStock");
    closeItemWindow();

    const construction = screen.getByRole("list", { name: "Construction status" }).getByRole("listitem");
    await expect.element(construction.filter({ hasText: "Balor Fomorian" }).getByText("57.4%")).toBeVisible();
    await expect.element(construction.filter({ hasText: "Razorback Armada" }).getByText("6.8%")).toBeVisible();

    await openTab("Events");
    await expect.element(screen.getByRole("heading", { name: /Invasions/ })).not.toBeInTheDocument();
    await openTab("Invasions");
    await expect.element(jupiter).toHaveAttribute("aria-expanded", "true");
  });

  it("shows the arbitration of this hour, the next ones and where they come from", async () => {
    const screen = await renderScreen();
    await openTab("Events");
    const arbitration = screen.getByRole("region", { name: "Arbitration" });
    await expect.element(arbitration.getByText("Tessera (Venus)")).toBeVisible();
    await expect.element(arbitration.getByText(/^Changes \d{2}:\d{2}$/)).toBeVisible();
    await expect.element(arbitration.getByText("Schedule from browse.wf. It can differ from the game.")).toBeVisible();
    const next = arbitration.getByRole("list", { name: "Next arbitrations" }).getByRole("listitem");
    expect(next.elements()).toHaveLength(2);
    await expect.element(next.filter({ hasText: "Interception" }).getByText("Grineer")).toBeVisible();
    await expect.element(next.filter({ hasText: "SolNode999" })).toBeVisible();
    await userEvent.click(arbitration.getByRole("button", { name: "Pin Arbitration to the modular window" }));
    expect(savedSettings().timerFavorites).toEqual(["cetus-cycle", "duviri-spiral", "arbitration"]);
  });

  it("groups the alerts of Gift From The Lotus with what they are for and what is missing", async () => {
    const screen = await renderScreen();
    await openTab("Events");
    const gifts = screen.getByRole("region", { name: "Gift From The Lotus" });
    await expect.element(gifts.getByRole("button", { name: "Caliban", exact: true })).toBeVisible();
    // Both end together, so only the heading counts down.
    await expect.element(gifts.getByText(/^\d+d \d+h \d+m$/)).toBeVisible();
    const tiles = gifts.getByRole("listitem");
    expect(tiles.elements()).toHaveLength(2);
    await expect.element(tiles.filter({ hasText: "Caliban Systems" }).getByText("Missing")).toBeVisible();
    await expect.element(tiles.filter({ hasText: "Caliban Blueprint" }).getByText("Missing")).not.toBeInTheDocument();
    await expect.element(screen.getByRole("region", { name: "Alerts (1)" }).getByText("Caliban")).not.toBeInTheDocument();
  });

  it("shows the location, levels and rewards of an alert", async () => {
    const screen = await renderScreen();
    await openTab("Events");
    const alerts = screen.getByRole("region", { name: "Alerts (1)" });
    for (const text of ["Kappa (Sedna)", "Level 20–30", "Orokin Catalyst Blueprint", "10,000 Credits"]) {
      await expect.element(alerts.getByText(text, { exact: true })).toBeVisible();
    }
  });

  it("opens the details of an event and of Darvo's deal, only when there are any", async () => {
    const screen = await renderScreen();
    await openTab("Events");
    await userEvent.click(screen.getByRole("button", { name: "Thermia Fractures", exact: true }));
    await expect.element(screen.getByText("Seal fractures across the Orb Vallis")).toBeVisible();
    await expect.element(screen.getByText("Opticor Vandal")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Darvo: Hikou Prime" }));
    await expect.element(screen.getByText("149 of 200")).toBeVisible();

    await expect.element(screen.getByText("Operation: Belly of the Beast")).toBeVisible();
    await expect.element(screen.getByRole("button", { name: "Operation: Belly of the Beast" })).not.toBeInTheDocument();
  });

  it("shows the fissures per relic tier, with the watched ones marked", async () => {
    const screen = await renderScreen();
    await openTab("Fissures");
    for (const tier of ["Lith", "Meso", "Neo", "Axi", "Requiem", "Omnia"]) {
      await expect.element(screen.getByRole("region", { name: new RegExp(`^${tier}`) })).toBeVisible();
    }
    const lith = screen.getByRole("region", { name: /^Lith/ });
    const missions = lith.getByRole("listitem");
    await expect.element(missions.first().getByText("Capture")).toBeVisible();
    await expect.element(missions.first().getByText("Watched")).toBeVisible();
    await expect.element(missions.last().getByText("Storm", { exact: true })).toBeVisible();
  });

  it("filters the fissures, says when a watched one is hidden and keeps the filter in another tab", async () => {
    const screen = await renderScreen();
    await openTab("Fissures");
    const mode = screen.getByRole("group", { name: "Fissure mode" });
    await userEvent.click(mode.getByText("Steel Path 1"));
    await expect.element(screen.getByText("Gabii (Ceres)")).toBeVisible();
    await expect.element(screen.getByText("Ukko (Void)")).not.toBeInTheDocument();
    await expect.element(screen.getByRole("region", { name: /^Lith/ }).getByText("None")).toBeVisible();
    await expect.element(screen.getByText("1 watched fissure is hidden")).toBeVisible();

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Mission type" }), "Survival");
    await expect.element(screen.getByText("No active fissures for this filter.")).toBeVisible();

    await openTab("World");
    await openTab("Fissures");
    await expect.element(screen.getByRole("combobox", { name: "Mission type" })).toHaveValue("Survival");
    await userEvent.click(screen.getByRole("button", { name: "Show all" }));
    await expect.element(screen.getByText("Ukko (Void)")).toBeVisible();
    await expect.element(screen.getByText(/is hidden/)).not.toBeInTheDocument();
  });

  it("shows how many relics open in each tier, with the accepted tiers together for Omnia", async () => {
    const screen = await renderScreen();
    await openTab("Fissures");
    const owned = async (tier: string) => {
      const label = screen.getByRole("region", { name: new RegExp(`^${tier}`) }).getByText(/^\d+ relics?$/);
      await expect.element(label).toBeVisible();
      return Number.parseInt(label.element().textContent, 10);
    };
    const accepted = [await owned("Lith"), await owned("Meso"), await owned("Neo"), await owned("Axi")];
    const total = accepted.reduce((sum, count) => sum + count, 0);
    expect(total).toBeGreaterThan(0);
    expect(await owned("Omnia")).toBe(total);
  });

  it("leaves the relics out without inventory data", async () => {
    mockWindows("main");
    mockIPC(
      (cmd) => {
        if (cmd === "fetch_worldstate") {
          const fissure = { id: "f", node: "Ukko (Void)", missionType: "Capture", enemy: "Corrupted", tier: "Lith", tierNum: 1, active: true };
          return { fissures: [{ ...fissure, expiry: new Date(Date.now() + 600_000).toISOString() }] };
        }
        if (cmd === "get_watched_fissures") return [];
        return cmd === "load_settings" ? "{}" : null;
      },
      { shouldMockEvents: true },
    );
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const screen = await render(
      <QueryClientProvider client={client}>
        <TimersScreen />
      </QueryClientProvider>,
    );
    await openTab("Fissures");
    await expect.element(screen.getByText("Ukko (Void)")).toBeVisible();
    await expect.element(screen.getByText(/relics?$/)).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Capture" }));
    await expect.element(screen.getByRole("button", { name: "Notify me next time" })).toBeVisible();
    await expect.element(screen.getByText("Your best relics")).not.toBeInTheDocument();
  });

  it("opens the details of a fissure and goes back, with the focus on the button that was used", async () => {
    const screen = await renderScreen();
    await openTab("Fissures");
    await userEvent.click(screen.getByRole("button", { name: "Extermination" }));
    const details = screen.getByRole("region", { name: "Neo Extermination" });
    for (const text of ["Gabii (Ceres)", "Corrupted", "Steel Path"]) {
      await expect.element(details.getByText(text, { exact: true })).toBeVisible();
    }
    await expect.element(details.getByText(/^\d+m \d+s$/)).toBeVisible();
    await expect.element(screen.getByRole("button", { name: "All fissures" })).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    await expect.element(screen.getByRole("button", { name: "Extermination" })).toHaveFocus();
  });

  it("lists the best relics for a fissure, the one worth most first", async () => {
    const screen = await renderScreen();
    await openTab("Fissures");
    await userEvent.click(screen.getByRole("button", { name: "Void Cascade" }));
    const best = screen.getByRole("list", { name: "Your best relics" }).getByRole("listitem");
    await expect.element(best.first()).toBeVisible();
    expect(best.elements().length).toBeLessThanOrEqual(5);
    const values = best.elements().map((row) => Number.parseFloat(/([\d.]+)p$/.exec(row.textContent)?.[1] ?? ""));
    expect(values).toEqual([...values].sort((a, b) => b - a));
    expect(values[0]).toBeGreaterThan(0);
    expect(best.first().element().textContent).toMatch(/\d+ owned/);

    await userEvent.click(screen.getByRole("button", { name: "All fissures" }));
    await userEvent.click(screen.getByRole("button", { name: "Disruption" }));
    await expect.element(screen.getByText("You have no relics for this fissure.")).toBeVisible();
  });

  it("saves and removes a watch for the next fissure like this one", async () => {
    const screen = await renderScreen();
    await openTab("Fissures");
    await userEvent.click(screen.getByRole("button", { name: "Void Cascade" }));
    await expect.element(screen.getByText("Watches Omnia · Void Cascade · Normal")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Notify me next time" }));
    await expect.element(screen.getByText("Watching Omnia · Void Cascade · Normal")).toBeVisible();
    expect(savedSettings().fissureWatches).toEqual([
      expect.objectContaining({ tier: "Lith" }),
      { id: expect.any(String) as string, tier: "Omnia", missionType: "Void Cascade", variant: "normal" },
    ]);
    await userEvent.click(screen.getByRole("button", { name: "Stop watching" }));
    await expect.element(screen.getByRole("button", { name: "Notify me next time" })).toBeVisible();
    expect(savedSettings().fissureWatches).toHaveLength(1);
  });

  it("says that a saved watch does not notify while notifications are off", async () => {
    sessionStorage.setItem(
      "ff-mock-settings",
      JSON.stringify({ fissureNotifications: false, fissureWatches: [{ id: "w", tier: "Axi", missionType: "Survival", variant: "normal" }] }),
    );
    const screen = await renderScreen();
    await openTab("Fissures");
    await userEvent.click(screen.getByRole("button", { name: "Survival" }));
    await expect.element(screen.getByText("Notifications are off")).toBeVisible();
    await expect.element(screen.getByRole("button", { name: "Turn on" })).toBeVisible();
  });

  it("saves several tiers, missions and modes as one watch, and removes it as one", async () => {
    const screen = await renderScreen();
    await openTab("Fissures");
    const watches = screen.getByRole("list", { name: "Saved watches" });
    await expect.element(watches.getByText("Lith · Capture")).toBeVisible();

    await userEvent.click(screen.getByRole("button", { name: "Add watch" }));
    const form = screen.getByRole("form", { name: "New watch" });
    for (const choice of ["Neo", "Axi", "Steel Path", "Survival", "Defense"]) {
      await userEvent.click(form.getByRole("button", { name: choice, exact: true }));
    }
    await userEvent.click(form.getByRole("button", { name: "Save watch" }));
    await expect.element(form).not.toBeInTheDocument();
    await expect.element(watches.getByText("Neo, Axi · Defense, Survival · Steel Path")).toBeVisible();
    expect(savedSettings().fissureWatches).toHaveLength(5);

    await userEvent.click(screen.getByRole("button", { name: "Remove watch Neo, Axi · Defense, Survival · Steel Path" }));
    await expect.element(watches.getByText(/^Neo, Axi/)).not.toBeInTheDocument();
    expect(savedSettings().fissureWatches).toHaveLength(1);
    await userEvent.click(screen.getByRole("button", { name: "Remove watch Lith · Capture" }));
    await expect.element(screen.getByText(/^No watches yet/)).toBeVisible();
  });

  it("closes the watch form in every way, with the focus back on its button", async () => {
    const screen = await renderScreen();
    await openTab("Fissures");
    const add = screen.getByRole("button", { name: "Add watch" });
    const form = screen.getByRole("form", { name: "New watch" });
    for (const name of ["Close the form", "Cancel"]) {
      await userEvent.click(add);
      await expect.element(form.getByRole("button", { name: "Lith", exact: true })).toHaveFocus();
      await userEvent.click(form.getByRole("button", { name }));
      await expect.element(form).not.toBeInTheDocument();
      await expect.element(add).toHaveFocus();
    }
    await userEvent.click(add);
    await expect.element(form).toBeVisible();
    await userEvent.click(add);
    await expect.element(form).not.toBeInTheDocument();
  });

  it("does not save a watch for everything or one that exists", async () => {
    const screen = await renderScreen();
    await openTab("Fissures");
    await userEvent.click(screen.getByRole("button", { name: "Add watch" }));
    const form = screen.getByRole("form", { name: "New watch" });
    const save = form.getByRole("button", { name: "Save watch" });
    await expect.element(save).toBeDisabled();
    await expect.element(form.getByText("Choose at least one tier, mission or mode.")).toBeVisible();

    await userEvent.click(form.getByRole("button", { name: "Lith", exact: true }));
    await expect.element(save).toBeEnabled();
    await userEvent.click(form.getByRole("button", { name: "Capture", exact: true }));
    await expect.element(form.getByText("You already have this watch.")).toBeVisible();

    // Storms have their own missions, so Capture is dropped.
    await userEvent.click(form.getByRole("button", { name: "Storm", exact: true }));
    await expect.element(form.getByRole("button", { name: "Capture", exact: true })).not.toBeInTheDocument();
    await expect.element(save).toBeEnabled();
  });

  it("keeps a saved watch for everything and says what it does", async () => {
    sessionStorage.setItem("ff-mock-settings", JSON.stringify({ fissureWatches: [{ id: "w", tier: "Any", missionType: "Any", variant: "any" }] }));
    const screen = await renderScreen();
    await openTab("Fissures");
    await expect.element(screen.getByRole("button", { name: "Remove watch Every fissure" })).toBeVisible();
    await expect.element(screen.getByText(/^The watch for every fissure notifies you/)).toBeVisible();
  });

  it("shows an empty state in every tab", async () => {
    const screen = await renderScreen("?scenario=empty");
    await expect.element(screen.getByText("No world cycles right now.")).toBeVisible();
    await openTab("Fissures");
    await expect.element(screen.getByText("No active fissures.")).toBeVisible();
    await openTab("Daily & Weekly");
    await expect.element(screen.getByText("No daily or weekly activities right now.")).toBeVisible();
    await openTab("Events");
    await expect.element(screen.getByText("No events right now.")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "News" }));
    await expect.element(screen.getByText("No news right now.")).toBeVisible();
  });

  it("shows an error with a retry action in every tab", async () => {
    const screen = await renderScreen("?scenario=error");
    for (const tab of ["World", "Fissures", "Daily & Weekly", "Events"] as const) {
      await openTab(tab);
      await expect.element(page.getByRole("alert").getByText("Could not load the worldstate")).toBeVisible();
      await expect.element(screen.getByRole("button", { name: "Retry" })).toBeVisible();
    }
    await expect.element(screen.getByText("No events right now.")).not.toBeInTheDocument();
    await expect.element(screen.getByRole("button", { name: "News" })).toBeDisabled();
  });
});
