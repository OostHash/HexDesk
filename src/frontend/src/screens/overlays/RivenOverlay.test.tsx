import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { emit, listen } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { afterEach, expect, it, vi } from "vitest";
import { page } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react";
import { PREVIEW_VIEW, type RivenView } from "../../domain/rivenOverlay";
import { RivenOverlay } from "./RivenOverlay";

afterEach(async () => {
  await cleanup();
  clearMocks();
});

function setup() {
  const calls: Array<{ cmd: string; args: unknown }> = [];
  mockWindows("riven-overlay");
  mockIPC(
    (cmd, args) => {
      calls.push({ cmd, args });
      if (cmd === "save_riven_roll") return "roll-1";
      // The window as the backend creates it: 300 by 120 at 100 % scale.
      if (cmd === "plugin:window|inner_size") return { width: 300, height: 120 };
      if (cmd === "plugin:window|scale_factor") return 1;
      return null;
    },
    { shouldMockEvents: true },
  );
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return { client, calls };
}

const mount = (client: QueryClient) =>
  render(
    <QueryClientProvider client={client}>
      <RivenOverlay />
    </QueryClientProvider>,
  );

/** Sends a view once the window listens. */
async function show(view: RivenView) {
  await vi.waitFor(async () => {
    await emit("riven-view", view);
    expect(page.getByText("Scanning stats…").query()).toBeNull();
  });
}

/** A reroll as the backend sends it, with the classes and comparison it works out. */
const comparison: Extract<RivenView, { kind: "result" }> = {
  kind: "result",
  preview: false,
  rollCount: 2,
  weapon: "tenora prime",
  isComparison: true,
  ocrRaw: "",
  analysis: PREVIEW_VIEW.kind === "result" ? PREVIEW_VIEW.analysis : null,
  rolledStats: [
    { name: "Critical Chance", value: "+170%", positive: true, class: "wanted" },
    { name: "Zoom", value: "-25%", positive: false, class: "safe" },
  ],
  originalStats: [
    { name: "Toxin", value: "+90%", positive: true, class: "wanted" },
    { name: "Damage to Corpus", value: "-15%", positive: false, class: "harmful" },
  ],
  comparison: { verdict: "better", rolled: { level: "good", score: 0.67 }, original: { level: "mediocre", score: 0.67 } },
};

it("confirms a live view it drew, with its number", async () => {
  const { client, calls } = setup();
  await mount(client);
  await vi.waitFor(async () => {
    await emit("riven-view", { kind: "scanning", rollCount: 1, view: 7 });
    expect(calls.some((c) => c.cmd === "overlay_rendered")).toBe(true);
  });
  await expect.element(page.getByText("Scanning stats…")).toBeVisible();
  expect(calls.find((c) => c.cmd === "overlay_rendered")?.args).toEqual({ overlay: "riven", view: 7, summary: "scanning, roll 1" });
});

it("shows the Settings preview only while no live check is shown", async () => {
  const { client } = setup();
  await mount(client);
  await show({ ...comparison, view: 3 });
  await emit("riven-preview", {});
  await expect.element(page.getByRole("button", { name: "Refresh" })).toBeVisible();
  await emit("riven-view", null);
  await vi.waitFor(async () => {
    await emit("riven-preview", {});
    expect(page.getByRole("heading", { name: "Tenora Prime" }).query()).not.toBeNull();
  });
});

it("shows the score, the verdict and each rolled stat once", async () => {
  const { client } = setup();
  await mount(client);
  await show(PREVIEW_VIEW);
  await expect.element(page.getByRole("heading", { name: "Tenora Prime" })).toBeVisible();
  await expect.element(page.getByText("78%")).toBeVisible();
  await expect.element(page.getByText("Good — usable")).toBeVisible();
  await expect.element(page.getByRole("progressbar", { name: "Score" })).toBeVisible();
  // The stats that make a good roll: on the roll or still missing.
  await expect.element(page.getByText("Good roll for Tenora Prime")).toBeVisible();
  const wantedList = page.getByRole("list", { name: "Good stats" }).getByRole("listitem");
  await expect.element(wantedList).toHaveLength(3);
  await expect.element(wantedList.first()).toHaveTextContent("Critical Chance, on this roll");
  await expect.element(wantedList.last()).toHaveTextContent("Toxin, missing");
  const rolled = page.getByRole("region", { name: "Rolled stats" }).getByRole("listitem");
  await expect.element(rolled).toHaveLength(4);
  await expect.element(rolled.first()).toHaveTextContent("Critical Chance+180%good");
  await expect.element(rolled.nth(2)).toHaveTextContent("Multi-shot+85%not needed");
  await expect.element(rolled.last()).toHaveTextContent("Damage to Corpus-20%harmful");
});

it("leads with the combination the backend ranks first and lists the others under or instead", async () => {
  const { client } = setup();
  await mount(client);
  if (PREVIEW_VIEW.kind !== "result" || !PREVIEW_VIEW.analysis) throw new Error("the preview has an analysis");
  const analysis = {
    ...PREVIEW_VIEW.analysis,
    // As the backend sends them: best fit first.
    alternatives: [
      {
        label: "Option 2",
        matched: ["Critical Chance", "Damage to Grineer"],
        missing: [],
        unneeded: [],
        wanted: 2,
        score: 1,
        verdict: "GREAT ROLL — Consider keeping",
        level: "great" as const,
      },
      {
        label: "Option 1",
        matched: ["Critical Chance"],
        missing: ["Toxin"],
        unneeded: [],
        wanted: 2,
        score: 0.5,
        verdict: "MEDIOCRE — Keep rolling",
        level: "mediocre" as const,
      },
    ],
  };
  await show({ ...PREVIEW_VIEW, analysis });
  await expect.element(page.getByText("2 of 2 good stats")).toBeVisible();
  await expect.element(page.getByText("100%")).toBeVisible();
  await expect.element(page.getByText("Great roll — Consider keeping")).toBeVisible();
  await expect.element(page.getByText("Or instead")).toBeVisible();
  const others = page.getByRole("list", { name: "Other good combinations" }).getByRole("listitem");
  await expect.element(others).toHaveLength(1);
  await expect.element(others.first()).toHaveTextContent("Critical Chance + Toxin1 of 2");
});

it("names the harmless negatives a roll without a negative can still get", async () => {
  const { client } = setup();
  await mount(client);
  const negatives = page.getByText("And a harmless negative: Zoom, Recoil.");
  if (PREVIEW_VIEW.kind !== "result" || !PREVIEW_VIEW.analysis) throw new Error("the preview shows an analysis");
  await show({ ...PREVIEW_VIEW, analysis: { ...PREVIEW_VIEW.analysis, safe_negatives_present: [], harmful_negatives: [] } });
  await expect.element(negatives).toBeVisible();
  await show(PREVIEW_VIEW);
  await expect.element(negatives).not.toBeInTheDocument();
});

it("shows the new and the original roll of a comparison", async () => {
  const { client } = setup();
  await mount(client);
  await show(comparison);
  await expect.element(page.getByRole("button", { name: "Refresh" })).toBeVisible();
  const fresh = page.getByRole("region", { name: "New roll" }).getByRole("listitem");
  await expect.element(fresh.last()).toHaveTextContent("Zoom-25%harmless");
  const original = page.getByRole("region", { name: "Original roll" }).getByRole("listitem");
  await expect.element(original.first()).toHaveTextContent("Toxin+90%good");
  await expect.element(original.last()).toHaveTextContent("Damage to Corpus-15%harmful");
  await expect.element(page.getByText("New roll is better")).toBeVisible();
  await expect.element(page.getByText("New: good, 67%. Original: mediocre, 67%.")).toBeVisible();
});

it("says so when the card could not be read", async () => {
  const { client } = setup();
  await mount(client);
  await show({ ...comparison, analysis: null, rolledStats: [], originalStats: [], comparison: null, weapon: "tenora", ocrRaw: "OCR ERROR: x" });
  await expect.element(page.getByText(/^Could not read card stats/)).toHaveTextContent("Could not read card statsWeapon: “tenora”");
});

it("shows raw OCR when the weapon has no database entry", async () => {
  const { client } = setup();
  await mount(client);
  await show({ ...comparison, analysis: null, isComparison: false, comparison: null, ocrRaw: "SOME RIVEN" });
  await expect.element(page.getByText("No database entry for Tenora Prime")).toBeVisible();
  await expect.element(page.getByText("Raw OCR")).toBeVisible();
});

it("saves the roll and tells the other windows", async () => {
  const { client, calls } = setup();
  const saved = vi.fn();
  await listen("riven-roll-saved", saved);
  await mount(client);
  await show(PREVIEW_VIEW);
  await page.getByRole("button", { name: "Save this roll" }).click();
  await expect.element(page.getByRole("status")).toHaveTextContent("Roll saved.");
  const save = calls.find((c) => c.cmd === "save_riven_roll");
  expect(save?.args).toMatchObject({ weapon: "Tenora Prime" });
  expect(JSON.parse((save?.args as { statsJson: string }).statsJson)).toMatchObject([
    { name: "Critical Chance", value: "+180%", positive: true },
    { name: "Damage to Grineer", value: "+145%", positive: true },
    { name: "Multi-shot", value: "+85%", positive: true },
    { name: "Damage to Corpus", value: "-20%", positive: false },
  ]);
  expect((save?.args as { label: string }).label).toMatch(/^Tenora Prime · Roll #4 · \d+ \w+$/);
  await vi.waitFor(() => {
    expect(saved).toHaveBeenCalled();
  });
});

it("asks the backend for a new check and to close a live check", async () => {
  const { client, calls } = setup();
  await mount(client);
  await show({ ...comparison, isComparison: false, comparison: null, view: 4 });
  await page.getByRole("button", { name: "New roll" }).click();
  await vi.waitFor(() => {
    expect(calls.some((c) => c.cmd === "check_riven")).toBe(true);
  });
  await page.getByRole("button", { name: "Close riven check" }).click();
  await vi.waitFor(() => {
    expect(calls.some((c) => c.cmd === "overlay_closed")).toBe(true);
  });
});

it("hands a closed preview back to the backend instead of hiding its own window", async () => {
  const { client, calls } = setup();
  await mount(client);
  await vi.waitFor(async () => {
    await emit("riven-preview", {});
    expect(page.getByRole("button", { name: "Close riven check" }).query()).not.toBeNull();
  });
  await emit("riven-preview-close", {});
  await vi.waitFor(() => {
    expect(calls.some((c) => c.cmd === "hide_riven_window")).toBe(true);
  });
  expect(calls.some((c) => c.cmd === "plugin:window|hide")).toBe(false);
});

it("tells the backend it listens once its listeners are registered", async () => {
  const { client, calls } = setup();
  await mount(client);
  await vi.waitFor(() => {
    expect(calls.some((c) => c.cmd === "overlay_window_ready")).toBe(true);
  });
});

it("sizes its window to the card, with nothing empty under it", async () => {
  const { client, calls } = setup();
  await mount(client);
  await show({ ...comparison, view: 2 });
  const card = page.getByRole("main", { name: "Riven check" }).element() as HTMLElement;
  await vi.waitFor(() => {
    const sizes = calls.filter((c) => c.cmd === "plugin:window|set_size");
    expect(sizes.at(-1)?.args).toMatchObject({ value: { size: { width: 300, height: Math.ceil(card.offsetHeight) } } });
  });
});
