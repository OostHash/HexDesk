import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { afterEach, expect, it, vi } from "vitest";
import { page } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react";
import { OverlayStatus } from "./OverlayStatus";

afterEach(async () => {
  await cleanup();
  clearMocks();
});

function setup(settings: Record<string, unknown> = {}) {
  const calls: string[] = [];
  const args: Array<{ cmd: string; args: unknown }> = [];
  mockWindows("overlay-status");
  mockIPC(
    (cmd, payload) => {
      calls.push(cmd);
      args.push({ cmd, args: payload });
      if (cmd === "load_settings") return JSON.stringify(settings);
      // Where the backend put the status line: 440 wide, centred on x = 960.
      if (cmd === "plugin:window|outer_position") return { x: 740, y: 66 };
      if (cmd === "plugin:window|inner_size") return { width: 440, height: 52 };
      if (cmd === "plugin:window|scale_factor") return 1;
      return null;
    },
    { shouldMockEvents: true },
  );
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return { calls, args, client };
}

const mount = (client: QueryClient) =>
  render(
    <QueryClientProvider client={client}>
      <OverlayStatus />
    </QueryClientProvider>,
  );

it("shows backend status without taking the mouse", async () => {
  const { calls, client } = setup();
  await mount(client);

  await vi.waitFor(async () => {
    await emit("status-line", "Reading relic list…");
    expect(page.getByRole("status").query()).not.toBeNull();
  });
  await expect.element(page.getByRole("status")).toHaveTextContent("Reading relic list…");
  expect(calls).toContain("plugin:window|set_ignore_cursor_events");
  expect(calls).toContain("show_overlay_status_window");
});

it("tells the backend it listens, and goes off screen once the status line is empty", async () => {
  const { calls, client } = setup({ overlayStatus: { durationSeconds: 1 } });
  await mount(client);
  await vi.waitFor(() => {
    expect(calls).toContain("overlay_window_ready");
  });
  await emit("status-line", "Reading relic list…");
  await expect.element(page.getByRole("status")).toBeVisible();
  expect(calls).not.toContain("park_overlay_status_window");
  await vi.waitFor(
    () => {
      expect(page.getByRole("status").query()).toBeNull();
      expect(calls).toContain("park_overlay_status_window");
    },
    { timeout: 3000 },
  );
});

it("stays hidden when the status overlay is turned off", async () => {
  const { calls, client } = setup({ overlayStatus: { enabled: false } });
  await mount(client);
  await vi.waitFor(async () => {
    await emit("status-line", "Reading relic list…");
    expect(calls).toContain("plugin:window|set_ignore_cursor_events");
  });
  expect(page.getByRole("status").query()).toBeNull();
  expect(calls).not.toContain("show_overlay_status_window");
});

it("shows the scoped testing prompt even when ordinary status is off", async () => {
  const { client } = setup({ overlayStatus: { enabled: false } });
  await mount(client);

  await vi.waitFor(async () => {
    await emit("testing-feedback", { visible: true, flow: "reward", timeoutMs: 15_000 });
    expect(page.getByLabelText("Testing feedback").query()).not.toBeNull();
  });
  await expect.element(page.getByText("Did HexDesk read the relic reward correctly?")).toBeVisible();
  await expect.element(page.getByRole("progressbar", { name: "Time left to answer" })).toBeVisible();
  await expect.element(page.getByText("Page Up", { exact: true })).toBeVisible();
  await expect.element(page.getByText("Page Down", { exact: true })).toBeVisible();

  await emit("testing-feedback", { visible: false });
  await vi.waitFor(() => {
    expect(page.getByLabelText("Testing feedback").query()).toBeNull();
  });
});

it("names the keys the player chose to answer the testing prompt", async () => {
  const { client } = setup({ testingCorrectKey: "F1", testingWrongKey: "F2" });
  await mount(client);

  await vi.waitFor(async () => {
    await emit("testing-feedback", { visible: true, flow: "riven", timeoutMs: 15_000 });
    expect(page.getByLabelText("Testing feedback").query()).not.toBeNull();
  });
  await expect.element(page.getByText("F1", { exact: true })).toBeVisible();
  await expect.element(page.getByText("F2", { exact: true })).toBeVisible();
});

it("confirms a testing answer in the game for a few seconds, even when ordinary status is off", async () => {
  const { client } = setup({ overlayStatus: { enabled: false } });
  await mount(client);

  await vi.waitFor(async () => {
    await emit("testing-notice", { text: "Kept for your test report. Export it from the HexDesk header.", tone: "success" });
    expect(page.getByLabelText("Testing result").query()).not.toBeNull();
  });
  await expect.element(page.getByText("Kept for your test report.", { exact: false })).toBeVisible();
});

it("widens with the overlay size, keeps room for its shadow and stays centred where the backend put it", async () => {
  const { args, client } = setup({ overlayScales: { status: 1.5 } });
  await mount(client);
  await vi.waitFor(async () => {
    await emit("status-line", "Reading relic list…");
    expect(page.getByRole("status").query()).not.toBeNull();
  });
  await vi.waitFor(() => {
    expect(args.filter((c) => c.cmd === "plugin:window|set_size").at(-1)?.args).toMatchObject({ value: { size: { width: 732 } } });
    expect(args.filter((c) => c.cmd === "plugin:window|set_position").at(-1)?.args).toMatchObject({ value: { position: { x: 594, y: 66 } } });
  });
});
