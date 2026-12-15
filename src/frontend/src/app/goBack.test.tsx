import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import "../theme/index.css";
import { resetMockSettings } from "../dev/fixtures/settings";
import { installMocks } from "../dev/installMocks";
import { TimersScreen } from "../screens/timers/TimersScreen";
import { AppShell } from "./AppShell";
import { ItemWindowHost } from "./ItemWindowHost";
import { useWindowHistory } from "./useWindowHistory";

/** The main window as far as going back concerns it: a screen with details and the item window. */
function Window() {
  const main = useWindowHistory();
  return (
    <>
      <main ref={main}>
        <TimersScreen />
      </main>
      <ItemWindowHost />
    </>
  );
}

const mouse = (button: number) => {
  document.body.dispatchEvent(new MouseEvent("mouseup", { button, bubbles: true, cancelable: true }));
};
const mouseBack = () => {
  mouse(3);
};
const mouseForward = () => {
  mouse(4);
};

describe("going back in the main window", () => {
  beforeEach(() => {
    resetMockSettings();
  });
  afterEach(() => {
    clearMocks();
  });

  it("closes the item window, then the details, and returns the focus each time", async () => {
    installMocks("");
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const screen = await render(
      <QueryClientProvider client={client}>
        <Window />
      </QueryClientProvider>,
    );
    await userEvent.click(screen.getByRole("tab", { name: "Daily & Weekly" }));
    const card = screen.getByRole("button", { name: "The Descendia", exact: true });
    await userEvent.click(card);
    const reward = screen.getByRole("button", { name: "Uriel Systems Blueprint" });
    await userEvent.click(reward);
    await expect.element(screen.getByRole("dialog")).toBeVisible();

    mouseBack();
    await expect.element(screen.getByRole("dialog")).not.toBeInTheDocument();
    await expect.element(reward).toHaveFocus();

    await userEvent.keyboard("{Alt>}{ArrowLeft}{/Alt}");
    await expect.element(card).toHaveFocus();

    // Forward opens both again.
    mouseForward();
    await expect.element(screen.getByRole("button", { name: "All activities" })).toHaveFocus();
    mouseForward();
    await expect.element(screen.getByRole("dialog", { name: "Uriel Systems Blueprint" })).toBeVisible();
    // Closing with Escape is the same step back.
    await userEvent.keyboard("{Escape}");
    await expect.element(screen.getByRole("dialog")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "All activities" }));
    await expect.element(card).toHaveFocus();

    // Alt+Left on the tab bar goes back, it does not choose the tab beside it.
    await userEvent.click(screen.getByRole("tab", { name: "Nightwave" }));
    await userEvent.keyboard("{Alt>}{ArrowLeft}{/Alt}");
    const tab = screen.getByRole("tab", { name: "Daily & Weekly" });
    await expect.element(tab).toHaveAttribute("aria-selected", "true");
    await expect.element(tab).toHaveFocus();
  });

  it("goes back and forward through screens, tabs and settings", async () => {
    installMocks("");
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const screen = await render(
      <QueryClientProvider client={client}>
        <AppShell />
      </QueryClientProvider>,
    );
    const nav = screen.getByRole("navigation", { name: "Main" });
    const shown = (name: string) => expect.element(screen.getByRole("heading", { level: 1, name })).toBeInTheDocument();
    const tab = (name: string) => screen.getByRole("tab", { name, exact: true });

    await userEvent.click(nav.getByRole("button", { name: "Timers" }));
    await userEvent.click(tab("Duviri"));
    await userEvent.click(nav.getByRole("button", { name: "Settings" }));
    await userEvent.click(screen.getByRole("navigation", { name: "Settings" }).getByRole("button", { name: "Appearance" }));

    mouseBack();
    await expect.element(screen.getByRole("heading", { level: 2, name: "General" })).toBeVisible();
    mouseBack();
    await shown("Timers");
    await expect.element(tab("Duviri")).toHaveAttribute("aria-selected", "true");
    await expect.element(tab("Duviri")).toHaveFocus();
    mouseBack();
    await expect.element(tab("World")).toHaveAttribute("aria-selected", "true");
    mouseBack();
    await shown("Inventory");

    mouseForward();
    mouseForward();
    await shown("Timers");
    await expect.element(tab("Duviri")).toHaveAttribute("aria-selected", "true");
    mouseForward();
    mouseForward();
    await expect.element(screen.getByRole("heading", { level: 2, name: "Appearance" })).toBeVisible();
  });
});
