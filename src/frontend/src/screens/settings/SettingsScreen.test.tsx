import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { useState } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react";
import { upgradesKeys } from "../../api/inventory";
import { setOcrModelProgress } from "../../api/settings";
import type { OcrModelStatus } from "../../domain/settings";
import { mockSession } from "../../dev/fixtures/trading";
import { customAccentStart } from "../../state/preferences";
import { currentScreen, type SettingsTab } from "../../state/history";
import { SettingsScreen } from "./SettingsScreen";
import type { WfmSessionData } from "../../domain/trading";

type Call = { cmd: string; args: unknown };

beforeEach(() => {
  localStorage.clear();
});

afterEach(async () => {
  await cleanup();
  clearMocks();
});

/** A backend whose settings file merges saves, like the real one. */
function setup(
  initial: {
    settings?: Record<string, unknown>;
    session?: WfmSessionData | null;
    update?: string | null;
    models?: OcrModelStatus["state"];
    downloadError?: string;
    /** Resolves when the download is done; at once when left out. */
    download?: Promise<void>;
  } = {},
) {
  let models = initial.models ?? "missing";
  const calls: Call[] = [];
  let settings: Record<string, unknown> = { ...initial.settings };
  mockWindows("main");
  mockIPC((cmd, args) => {
    calls.push({ cmd, args });
    switch (cmd) {
      case "load_settings":
        return JSON.stringify(settings);
      case "save_settings":
        settings = { ...settings, ...(JSON.parse((args as { json: string }).json) as Record<string, unknown>) };
        return null;
      case "set_ocr_models":
        settings = { ...settings, ocrModels: (args as { enabled: boolean }).enabled };
        return null;
      case "get_ocr_model_status":
        return [{ name: "text-detection.onnx", bytes: 2_499_479, state: models }] satisfies OcrModelStatus[];
      case "remove_ocr_models":
        models = "missing";
        settings = { ...settings, ocrModels: false };
        return null;
      case "redownload_ocr_models":
        models = "missing";
        if (initial.downloadError) throw new Error(initial.downloadError);
        return (initial.download ?? Promise.resolve()).then(() => {
          models = "verified";
          return null;
        });
      case "wfm_get_session":
        return initial.session ?? null;
      case "get_item_list_status":
        return { count: 1200, recipe_count: 300 };
      case "get_system_locale":
        return "nl-NL";
      case "check_for_update":
        return initial.update ?? null;
      default:
        return null;
    }
  });
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const saved = () => settings;
  return { calls, client, saved };
}

function Harness({ initialTab }: { initialTab: SettingsTab }) {
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  return <SettingsScreen tab={tab} onTabChange={setTab} />;
}

const mount = (client: QueryClient, tab: SettingsTab = "general") =>
  render(
    <QueryClientProvider client={client}>
      <Harness initialTab={tab} />
    </QueryClientProvider>,
  );

it("lists the categories in a navigator and shows the chosen one beside it", async () => {
  const { client } = setup();
  await mount(client);
  const nav = page.getByRole("navigation", { name: "Settings" });
  await expect.element(nav.getByRole("button", { name: "General" })).toHaveAttribute("aria-current", "page");
  await expect.element(page.getByRole("heading", { name: "General", level: 2 })).toBeVisible();

  await nav.getByRole("button", { name: "Filters" }).click();
  await expect.element(nav.getByRole("button", { name: "Filters" })).toHaveAttribute("aria-current", "page");
  await expect.element(page.getByRole("heading", { name: "Filters", level: 2 })).toBeVisible();
  await expect.element(page.getByRole("combobox", { name: "Counts changes from" })).toBeVisible();
});

it("checks for updates on demand and says when HexDesk is up to date", async () => {
  const { client } = setup();
  await mount(client, "about");
  await page.getByRole("button", { name: "Check for updates" }).click();
  await expect.element(page.getByRole("status")).toHaveTextContent("HexDesk is up to date.");
  await expect.element(page.getByRole("button", { name: /^About HexDesk ?Version unknown$/ })).toBeVisible();
});

it("offers to install a found update and marks the HexDesk block until then", async () => {
  const { client, calls } = setup({ update: "2.4.0" });
  await mount(client, "about");
  await page.getByRole("button", { name: "Check for updates" }).click();
  await expect.element(page.getByRole("status")).toHaveTextContent("Version 2.4.0 is available.");
  await expect
    .element(page.getByRole("navigation", { name: "Settings" }).getByRole("button", { name: /^About HexDesk.*Update available$/ }))
    .toBeVisible();
  await page.getByRole("button", { name: "Install and restart" }).click();
  await vi.waitFor(() => {
    expect(calls.map((c) => c.cmd)).toContain("install_update");
  });
});

it("turns the memory scanner on in the settings file", async () => {
  const { client, saved } = setup();
  await mount(client);
  const toggle = page.getByRole("switch", { name: "Enable memory scanner" });
  await expect.element(toggle).not.toBeChecked();
  await toggle.click();
  await expect.element(toggle).toBeChecked();
  expect(saved().memoryScannerEnabled).toBe(true);
});

it("opens the HexDesk page from the block below the categories", async () => {
  const { client, calls } = setup();
  await mount(client);
  const block = page.getByRole("navigation", { name: "Settings" }).getByRole("button", { name: /^About HexDesk/ });
  await block.click();
  await expect.element(block).toHaveAttribute("aria-current", "page");
  await expect.element(page.getByRole("heading", { name: "About HexDesk", level: 2 })).toBeInTheDocument();
  await expect.element(page.getByText("derived from FrameForge", { exact: false })).toBeVisible();
  await page.getByRole("button", { name: "Third-party licences" }).click();
  expect(calls.some((c) => c.cmd === "open_third_party_licences")).toBe(true);
  await page.getByRole("button", { name: "Credits and data sources" }).click();
  await vi.waitFor(() => {
    expect(calls.find((c) => c.cmd === "plugin:opener|open_url")?.args).toMatchObject({
      url: "https://github.com/OostHash/HexDesk#credits-and-data-sources",
    });
  });
});

it("downloads the OCR models when the player allows them", async () => {
  const { client, saved, calls } = setup();
  await mount(client);
  const toggle = page.getByRole("switch", { name: "Read small text more accurately" });
  await expect.element(toggle).not.toBeChecked();
  await toggle.click();
  await vi.waitFor(() => {
    expect(saved().ocrModels).toBe(true);
  });
  expect(calls.find((call) => call.cmd === "set_ocr_models")?.args).toEqual({ enabled: true });
  await expect.element(page.getByText("The OCR models are downloaded and in use.")).toBeVisible();
  await expect.element(toggle).toBeChecked();
});

it("downloads the OCR models and shows how far it is", async () => {
  let finish = () => {};
  const download = new Promise<void>((resolve) => {
    finish = resolve;
  });
  const { client, calls } = setup({ download });
  await mount(client);
  const button = page.getByRole("button", { name: "Download", exact: true });
  await button.click();
  await expect.element(page.getByText("Preparing the OCR models…")).toBeVisible();
  await expect.element(button).toBeDisabled();

  setOcrModelProgress(client, { received: 4_200_000, total: 12_200_000 });
  await expect.element(page.getByText("4.2 of 12.2 MB")).toBeVisible();
  await expect.element(page.getByRole("progressbar", { name: "OCR model download" })).toHaveAttribute("value", "4200000");
  setOcrModelProgress(client, { received: 12_200_000, total: 12_200_000 });
  await expect.element(page.getByText("Verifying and preparing the OCR models…")).toBeVisible();

  finish();
  await expect.element(page.getByText("The OCR models are downloaded and verified.")).toBeVisible();
  await expect.element(page.getByText("text-detection.onnx (2.5 MB): verified")).toBeVisible();
  expect(calls.map((c) => c.cmd)).toContain("redownload_ocr_models");
});

it("downloads OCR models that are not verified again", async () => {
  const { client } = setup({ models: "invalid" });
  await mount(client);
  await expect.element(page.getByText("text-detection.onnx (2.5 MB): not verified")).toBeVisible();
  await page.getByRole("button", { name: "Download again" }).click();
  await expect.element(page.getByText("text-detection.onnx (2.5 MB): verified")).toBeVisible();
});

it("says why an OCR model download was refused", async () => {
  const { client } = setup({ models: "verified", downloadError: "did not match the expected size and SHA-256 checksum" });
  await mount(client);
  await page.getByRole("button", { name: "Download again" }).click();
  await expect.element(page.getByText("did not match the expected size and SHA-256 checksum", { exact: false })).toBeVisible();
  await expect.element(page.getByText("text-detection.onnx (2.5 MB): not downloaded")).toBeVisible();
});

it("removes the OCR models after a confirmation and stops using them", async () => {
  const { client, calls, saved } = setup({ settings: { ocrModels: true }, models: "verified" });
  await mount(client);
  await page.getByRole("button", { name: "Remove", exact: true }).click();
  expect(calls.map((c) => c.cmd)).not.toContain("remove_ocr_models");
  await page.getByRole("button", { name: "Remove models" }).click();
  await expect.element(page.getByText("The OCR models are removed and no longer used.")).toBeVisible();
  expect(saved().ocrModels).toBe(false);
  await expect.element(page.getByRole("switch", { name: "Read small text more accurately" })).not.toBeChecked();
  await expect.element(page.getByRole("button", { name: "Remove", exact: true })).toBeDisabled();
});

it("stores testing choices and can start the welcome flow again", async () => {
  const { client, saved } = setup({ settings: { onboardingCompleted: true } });
  await mount(client);

  await page.getByRole("switch", { name: "Help test HexDesk" }).click();
  await page.getByRole("combobox", { name: "Ask for feedback" }).selectOptions("every-3-flows");
  await page.getByRole("button", { name: /^About HexDesk/ }).click();
  await page.getByRole("button", { name: "Show welcome screen again" }).click();

  await vi.waitFor(() => {
    expect(saved()).toMatchObject({
      onboardingCompleted: false,
      testingEnabled: true,
      feedbackFrequency: "every-3-flows",
    });
  });
});

it("warns that testing needs both keys once one is removed", async () => {
  const { client, saved } = setup({ settings: { onboardingCompleted: true, testingEnabled: true } });
  await mount(client);

  await page.getByRole("button", { name: "Remove wrong key" }).click();
  await vi.waitFor(() => {
    expect(saved()).toMatchObject({ testingCorrectKey: "PageUp", testingWrongKey: "off" });
  });
  await expect.element(page.getByText("Testing needs both a correct and a wrong key.", { exact: false })).toBeVisible();
});

it("keeps the OCR models of an older settings file that chose ocrs", async () => {
  const { client } = setup({ settings: { ocrEngines: { title: "windows", relicList: "ocrs" } } });
  await mount(client);
  await expect.element(page.getByRole("switch", { name: "Read small text more accurately" })).toBeChecked();
});

it("no longer has a Foundry page size; it moved to the Foundry toolbar", async () => {
  const { client } = setup();
  await mount(client);
  await expect.element(page.getByRole("combobox", { name: "Items per page" })).not.toBeInTheDocument();
});

it("disables status automation while logged out", async () => {
  const { client } = setup();
  await mount(client, "market");
  await expect.element(page.getByText("Log in to warframe.market in Market → Trading to use these.")).toBeVisible();
  await expect.element(page.getByRole("switch", { name: "Go invisible on close" })).toBeDisabled();
});

it("shows the warframe.market account and logs out", async () => {
  const { client, calls } = setup({ session: mockSession("online", { user: "tenno" }) });
  await mount(client, "market");
  await expect.element(page.getByText("Logged in as tenno.")).toBeVisible();
  await page.getByRole("button", { name: "Log out" }).click();
  expect(calls.map((c) => c.cmd)).toContain("wfm_logout");
  await expect.element(page.getByRole("button", { name: "Log in on Trading" })).toBeVisible();
});

it("sends a logged-out player to Trading to log in", async () => {
  const { client } = setup();
  await mount(client, "market");
  await page.getByRole("button", { name: "Log in on Trading" }).click();
  expect(currentScreen()).toBe("market");
});

it("saves what Changed recently counts, defaulting to since HexDesk started", async () => {
  const { client, saved } = setup();
  await mount(client, "filters");
  const select = page.getByRole("combobox", { name: "Counts changes from" });
  await expect.element(select).toHaveValue("session");
  await select.selectOptions("Last 7 days");
  await vi.waitFor(() => {
    expect(saved().recentWindow).toBe("week");
  });
});

it("renames and deletes presets of the chosen page, keeping other pages", async () => {
  const presets = [
    { id: "a", name: "Primes", module: "inventory", createdAt: 1, filters: {} },
    { id: "b", name: "Ready", module: "foundry", createdAt: 2, filters: {} },
  ];
  const { client, saved } = setup({ settings: { filterPresets: { presets, restorePreviousFiltersOnPresetClick: false } } });
  await mount(client, "filters");
  await page.getByRole("button", { name: "Rename Primes" }).click();
  await page.getByRole("textbox", { name: "New name for Primes" }).fill("Prime parts");
  await page.getByRole("button", { name: "Save" }).click();
  await expect.element(page.getByText("Prime parts")).toBeVisible();

  await page.getByRole("button", { name: "Delete Prime parts" }).click();
  await page.getByRole("button", { name: "Delete", exact: true }).click();
  await expect.element(page.getByText("No presets yet.")).toBeVisible();
  const stored = saved().filterPresets as { presets: Array<{ id: string }> };
  expect(stored.presets.map((p) => p.id)).toEqual(["b"]);
});

it("stores what closing and minimizing do and how HexDesk starts", async () => {
  const { client, saved } = setup();
  await mount(client);
  const onClose = page.getByRole("group", { name: "On close" });
  await expect.element(onClose.getByRole("radio", { name: "Ask" })).toBeChecked();
  await onClose.getByText("Minimize to tray", { exact: true }).click();
  await page.getByRole("group", { name: "On minimize" }).getByText("Tray", { exact: true }).click();
  await page.getByRole("switch", { name: "Start with Windows" }).click();
  await page.getByRole("switch", { name: "Start minimized" }).click();
  await vi.waitFor(() => {
    expect(saved()).toMatchObject({ closeAction: "tray", minimizeAction: "tray", startWithWindows: true, startMinimized: true });
  });
});

it("picks a custom accent colour with the keyboard, the picker and as hex", async () => {
  // A preset value from the dark theme: readable there, too light for the light theme.
  const color = customAccentStart("rose");
  const { client } = setup();
  await mount(client, "appearance");
  const accents = page.getByRole("group", { name: "Accent colour" });
  await accents.getByRole("radio", { name: "Steel blue" }).click();
  // Arrow keys move from the last preset to Custom, like any radio group.
  await userEvent.keyboard("{ArrowRight}");
  await expect.element(accents.getByRole("radio", { name: "Custom" })).toBeChecked();
  expect(document.documentElement.dataset.accent).toBe("custom");
  // The picker opens from a button that shows the colour.
  await page.getByRole("button", { name: /^Custom accent colour: #/ }).click();
  const picker = page.getByRole("dialog", { name: "Custom accent colour" });
  await picker.getByRole("textbox", { name: "Custom accent colour: hex" }).fill(color);
  await expect.element(page.getByRole("button", { name: `Custom accent colour: ${color}` })).toBeInTheDocument();
  expect(JSON.parse(localStorage.getItem("hex-accent-custom") ?? "null")).toMatchObject({ color });
  // The hue slider follows the arrow keys.
  // The slider's input is visually hidden, as in any react-aria slider; focus it like Tab would.
  picker.getByRole("slider", { name: /hue/ }).element().focus();
  await userEvent.keyboard("{ArrowRight}");
  expect(JSON.parse(localStorage.getItem("hex-accent-custom") ?? "null")).not.toMatchObject({ color });
  await userEvent.keyboard("{ArrowLeft}");
  expect(JSON.parse(localStorage.getItem("hex-accent-custom") ?? "null")).toMatchObject({ color });
  await userEvent.keyboard("{Escape}");
  // A closed picker is hidden, so it is no longer an accessible dialog.
  await expect.element(picker).not.toBeInTheDocument();
  expect(document.documentElement.style.getPropertyValue("--hex-custom-accent-dark")).not.toBe("");
  await expect.element(page.getByText(/so text in this colour stays readable/)).toBeVisible();
  await accents.getByRole("radio", { name: "Amber" }).click();
  expect(document.documentElement.style.getPropertyValue("--hex-custom-accent-dark")).toBe("");
  // The Custom swatch keeps showing the chosen colour while a preset is in use.
  const swatch = accents.getByRole("radio", { name: "Custom" }).element().closest("label");
  expect(swatch?.style.background).not.toBe("");
  expect(swatch?.style.background).not.toContain("gradient");
});

it("stores the colour-blind palette and density as preferences", async () => {
  const { client } = setup();
  await mount(client, "appearance");
  await page.getByRole("switch", { name: "Colour-blind palette" }).click();
  expect(localStorage.getItem("ff-colorblind")).toBe("true");
  expect(document.documentElement.dataset.cvd).toBe("on");
  await page.getByText("Comfortable", { exact: true }).click();
  expect(localStorage.getItem("ff-density")).toBe("comfortable");
  expect(document.documentElement.dataset.density).toBe("comfortable");
  await page.getByRole("group", { name: "Theme" }).getByText("Light", { exact: true }).click();
  expect(localStorage.getItem("ff-theme")).toBe("light");
  expect(document.documentElement.dataset.resolvedTheme).toBe("light");
  await page.getByRole("group", { name: "Contrast" }).getByText("High", { exact: true }).click();
  expect(document.documentElement.dataset.resolvedContrast).toBe("high");
  await expect.element(page.getByText(/System locale: nl-NL/)).toBeVisible();
});

it("stores the accent colour and marks the chosen swatch", async () => {
  const { client } = setup();
  await mount(client, "appearance");
  const swatches = page.getByRole("group", { name: "Accent colour" });
  await expect.element(swatches.getByRole("radio", { name: "Amber" })).toBeChecked();
  await swatches.getByRole("radio", { name: "Teal" }).click();
  expect(localStorage.getItem("hex-accent")).toBe("teal");
  expect(document.documentElement.dataset.accent).toBe("teal");
  await expect.element(swatches.getByRole("radio", { name: "Teal" })).toBeChecked();
});

it("saves the name Credits are shown under", async () => {
  const { client, saved } = setup();
  await mount(client, "appearance");
  const choice = page.getByRole("combobox", { name: "Show Credits as" });
  await expect.element(choice).toHaveValue("credits");
  await choice.selectOptions("Höllars");
  await vi.waitFor(() => {
    expect(saved()).toMatchObject({ creditsStyle: "hollars" });
  });
  await expect.element(choice).toHaveValue("hollars");
});

it("clears the inventory cache only after confirming", async () => {
  const { client, calls } = setup();
  client.setQueryData(upgradesKeys.all, { socketed_shards: {}, forma_counts: { "/a": 3 } });
  await mount(client, "data");
  await expect.element(page.getByText("1,200 items · 300 recipes cached")).toBeVisible();
  await page.getByRole("button", { name: "Clear cache" }).click();
  expect(calls.some((c) => c.cmd === "clear_cache")).toBe(false);
  await page.getByRole("dialog", { name: "Clear the inventory cache?" }).getByRole("button", { name: "Clear cache" }).click();
  await expect.element(page.getByText("Cache cleared.")).toBeVisible();
  expect(calls.some((c) => c.cmd === "clear_cache")).toBe(true);
  // Shards and Forma come from the backend again, which cleared them too.
  expect(client.getQueryState(upgradesKeys.all)?.isInvalidated).toBe(true);
});

it("clears the images and leaves the inventory alone", async () => {
  const { client, calls } = setup();
  await mount(client, "data");
  await page.getByRole("button", { name: "Clear images" }).click();
  await expect.element(page.getByText("Images removed.")).toBeVisible();
  expect(calls.some((c) => c.cmd === "clear_images")).toBe(true);
  expect(calls.some((c) => c.cmd === "clear_cache")).toBe(false);
});

it("refreshes the catalogue and reports the result", async () => {
  const { client } = setup();
  mockIPC((cmd) => {
    if (cmd === "fetch_item_list") return 1250;
    if (cmd === "get_item_list_status") return { count: 1250, recipe_count: 310 };
    if (cmd === "load_settings") return "{}";
    return null;
  });
  await mount(client, "data");
  await page.getByRole("button", { name: "Refresh catalogue" }).click();
  await expect.element(page.getByText("Loaded 1,250 items, 310 recipes.")).toBeVisible();
});

it("clears the catalogue with the scanner stopped and leaves the inventory alone", async () => {
  const { client } = setup();
  const commands: string[] = [];
  let failing = false;
  mockIPC((cmd) => {
    commands.push(cmd);
    if (cmd === "get_monitor_status") return true;
    if (cmd === "clear_catalogue") {
      if (failing) throw new Error("no connection");
      return 1250;
    }
    if (cmd === "get_item_list_status") return { count: 1250, recipe_count: 310 };
    if (cmd === "load_settings") return "{}";
    return null;
  });
  await mount(client, "data");
  const button = page.getByRole("button", { name: "Clear catalogue" });
  await button.click();
  await expect.element(page.getByText("Loaded 1,250 items, 310 recipes.")).toBeVisible();
  expect(commands.filter((c) => ["stop_monitor", "clear_catalogue", "start_monitor", "clear_cache"].includes(c))).toEqual([
    "stop_monitor",
    "clear_catalogue",
    "start_monitor",
  ]);

  failing = true;
  await button.click();
  await expect.element(page.getByText(/no connection/)).toBeVisible();
  // The scanner runs again after a failure too.
  await vi.waitFor(() => {
    expect(commands.filter((c) => c === "start_monitor")).toHaveLength(2);
  });
});
