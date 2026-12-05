import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { afterEach, expect, it, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react";
import { appKeys } from "../api/app";
import { AppLifecycle } from "./AppLifecycle";
import { mockSession } from "../dev/fixtures/trading";
import type { WfmSessionData } from "../domain/trading";

type Call = { cmd: string; args: unknown };

afterEach(async () => {
  await cleanup();
  clearMocks();
});

/** Mocks the backend; settings and session are mutable so a test can change them. */
function setup(initial: { settings?: Record<string, unknown>; session?: WfmSessionData | null } = {}) {
  const calls: Call[] = [];
  const state = { settings: initial.settings ?? {}, session: initial.session ?? null, monitoring: false };
  mockWindows("main");
  mockIPC(
    (cmd, args) => {
      calls.push({ cmd, args });
      switch (cmd) {
        case "load_settings":
          return JSON.stringify(state.settings);
        case "wfm_get_session":
          return state.session;
        case "get_monitor_status":
          return state.monitoring;
        case "start_monitor":
          state.monitoring = true;
          return null;
        case "stop_monitor":
          state.monitoring = false;
          return null;
        case "fetch_item_list":
          return 100;
        case "get_item_list_status":
          return { count: 100, recipe_count: 40 };
        default:
          return null;
      }
    },
    { shouldMockEvents: true },
  );
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const commands = (name: string) => calls.filter((c) => c.cmd === name);
  return { calls, state, client, commands };
}

const mount = (client: QueryClient) =>
  render(
    <QueryClientProvider client={client}>
      <AppLifecycle />
    </QueryClientProvider>,
  );

it("starts the memory scanner when the setting is on, and stops it when it goes off", async () => {
  const { state, client, commands } = setup({ settings: { memoryScannerEnabled: true } });
  await mount(client);
  await vi.waitFor(() => {
    expect(commands("start_monitor")).toHaveLength(1);
  });
  expect(client.getQueryData(appKeys.monitor)).toBe(true);

  state.settings = { memoryScannerEnabled: false };
  await client.invalidateQueries({ queryKey: ["settings"] });
  await vi.waitFor(() => {
    expect(commands("stop_monitor")).toHaveLength(1);
  });
  expect(client.getQueryData(appKeys.monitor)).toBe(false);
});

it("leaves the scanner off by default", async () => {
  const { client, commands } = setup();
  await mount(client);
  await vi.waitFor(() => {
    expect(commands("stop_monitor")).toHaveLength(1);
  });
  expect(commands("start_monitor")).toHaveLength(0);
});

it("loads the catalogue and warms the caches once at start", async () => {
  const { client, commands } = setup();
  await mount(client);
  await vi.waitFor(() => {
    expect(commands("fetch_item_list")).toEqual([{ cmd: "fetch_item_list", args: { force: false } }]);
  });
  expect(commands("get_wfm_top_items")).toHaveLength(1);
});

it("keeps the blob capture status in the cache", async () => {
  const { client } = setup();
  await mount(client);
  await vi.waitFor(async () => {
    await emit("blob-status", { stage: "scanning", detail: "Reading Warframe memory…" });
    expect(client.getQueryData(appKeys.blob)).toEqual({ stage: "scanning", detail: "Reading Warframe memory…" });
  });
  await emit("blob-status", { stage: "done", detail: "12 unique" });
  expect(client.getQueryData(appKeys.blob)).toEqual({ stage: "done", detail: "12 unique" });
});

it("quits through the backend, which goes invisible on warframe.market when the setting asks for it", async () => {
  const { client, calls } = setup({
    settings: { wfmInvisibleOnClose: true, closeAction: "quit" },
    session: mockSession("online", { user: "tenno" }),
  });
  await mount(client);
  await vi.waitFor(() => {
    expect(client.getQueryData(["settings"])).toEqual({ wfmInvisibleOnClose: true, closeAction: "quit" });
  });
  await vi.waitFor(async () => {
    await emit("tauri://close-requested");
    expect(calls.some((c) => c.cmd === "force_quit")).toBe(true);
  });
  expect(calls.some((c) => c.cmd === "wfm_set_status")).toBe(false);
});

it("hides the window in the tray on close when On close is Minimize to tray", async () => {
  const { client, commands } = setup({ settings: { closeAction: "tray" } });
  await mount(client);
  await vi.waitFor(() => {
    expect(client.getQueryData(["settings"])).toEqual({ closeAction: "tray" });
  });
  await vi.waitFor(async () => {
    await emit("tauri://close-requested");
    expect(commands("hide_main_window")).toHaveLength(1);
  });
  expect(commands("force_quit")).toHaveLength(0);
});

it("asks on close by default, and remembers the choice before quitting", async () => {
  const { client, calls, commands } = setup();
  await mount(client);
  await vi.waitFor(() => {
    expect(client.getQueryData(["settings"])).toEqual({});
  });
  await vi.waitFor(async () => {
    await emit("tauri://close-requested");
    await expect.element(page.getByRole("dialog", { name: "Close HexDesk?" })).toBeVisible();
  });
  expect(commands("force_quit")).toHaveLength(0);
  await userEvent.click(page.getByRole("checkbox", { name: "Remember my choice" }));
  await userEvent.click(page.getByRole("button", { name: "Quit", exact: true }));
  await vi.waitFor(() => {
    expect(commands("force_quit")).toHaveLength(1);
  });
  const order = calls.map((c) => c.cmd).filter((cmd) => cmd === "save_settings" || cmd === "force_quit");
  expect(order).toEqual(["save_settings", "force_quit"]);
  expect(commands("save_settings")[0]?.args).toEqual({ json: JSON.stringify({ closeAction: "quit" }) });
});

it("keeps asking when the choice is not remembered", async () => {
  const { client, commands } = setup();
  await mount(client);
  await vi.waitFor(() => {
    expect(client.getQueryData(["settings"])).toEqual({});
  });
  await vi.waitFor(async () => {
    await emit("tauri://close-requested");
    await expect.element(page.getByRole("dialog", { name: "Close HexDesk?" })).toBeVisible();
  });
  await userEvent.click(page.getByRole("button", { name: "Minimize to tray" }));
  await vi.waitFor(() => {
    expect(commands("hide_main_window")).toHaveLength(1);
  });
  expect(commands("save_settings")).toHaveLength(0);
});

it("quits when Quit is chosen in the tray menu", async () => {
  const { client, commands } = setup({ settings: { closeAction: "tray" } });
  await mount(client);
  await vi.waitFor(async () => {
    await emit("tray-quit");
    expect(commands("force_quit")).toHaveLength(1);
  });
  expect(commands("hide_main_window")).toHaveLength(0);
});
