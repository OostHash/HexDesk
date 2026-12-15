import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import "../theme/index.css";
import { resetMockSettings } from "../dev/fixtures/settings";
import { installMocks } from "../dev/installMocks";
import { useBackInput } from "../primitives/behavior";
import { TimersScreen } from "../screens/timers/TimersScreen";
import { ItemWindowHost } from "./ItemWindowHost";

/** The main window as far as going back concerns it: a screen with details and the item window. */
function Window() {
  useBackInput();
  return (
    <>
      <TimersScreen />
      <ItemWindowHost />
    </>
  );
}

const mouseBack = () => {
  document.body.dispatchEvent(new MouseEvent("mouseup", { button: 3, bubbles: true, cancelable: true }));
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

    // Nothing is left to go back from: the tab stays.
    mouseBack();
    await expect.element(card).toBeVisible();
    // Alt+Left on the tab bar does not choose the tab before it.
    const tab = screen.getByRole("tab", { name: "Daily & Weekly" });
    await userEvent.click(tab);
    await userEvent.keyboard("{Alt>}{ArrowLeft}{/Alt}");
    await expect.element(tab).toHaveAttribute("aria-selected", "true");
  });
});
