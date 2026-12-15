import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import { Modal } from "../overlay/Modal";
import { useBackInput, useBackStep } from "./backSteps";

const mouseBack = () => {
  const press = (type: string) => new MouseEvent(type, { button: 3, bubbles: true, cancelable: true });
  document.body.dispatchEvent(press("mousedown"));
  const released = press("mouseup");
  document.body.dispatchEvent(released);
  return released;
};

function Step({ open, goBack }: { open: boolean; goBack: () => void }) {
  useBackStep(open, goBack);
  return null;
}

function Page({ first, second }: { first?: () => void; second?: () => void }) {
  useBackInput();
  return (
    <>
      <Step open={second !== undefined} goBack={() => second?.()} />
      <Step open={first !== undefined} goBack={() => first?.()} />
    </>
  );
}

describe("going back", () => {
  it("goes back from what was opened last, not from what comes last on the page", async () => {
    const first = vi.fn();
    const second = vi.fn();
    const screen = await render(<Page first={first} />);
    await screen.rerender(<Page first={first} second={second} />);
    mouseBack();
    expect(second).toHaveBeenCalledTimes(1);
    expect(first).not.toHaveBeenCalled();
    await screen.rerender(<Page first={first} />);
    await userEvent.keyboard("{Alt>}{ArrowLeft}{/Alt}");
    expect(first).toHaveBeenCalledTimes(1);
    expect(second).toHaveBeenCalledTimes(1);
  });

  it("does nothing without a step, and keeps the webview from leaving the page", async () => {
    await render(<Page />);
    expect(mouseBack().defaultPrevented).toBe(true);
  });

  it("only reacts to Alt+Left on its own, once while it is held", async () => {
    const first = vi.fn();
    await render(<Page first={first} />);
    const key = (init: KeyboardEventInit) =>
      document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true, cancelable: true, ...init }));
    key({});
    key({ altKey: true, ctrlKey: true });
    key({ altKey: true, shiftKey: true });
    expect(first).not.toHaveBeenCalled();
    key({ altKey: true });
    key({ altKey: true, repeat: true });
    expect(first).toHaveBeenCalledTimes(1);
  });

  it("closes a dialog, or stays in one that only its buttons close", async () => {
    const below = vi.fn();
    function Dialogs() {
      const [open, setOpen] = useState(true);
      useBackInput();
      return (
        <>
          <Step open goBack={below} />
          <Modal
            open={open}
            onClose={() => {
              setOpen(false);
            }}
            title="Details"
          />
          <Modal open={!open} onClose={below} title="Busy" closeOnEscape={false} />
        </>
      );
    }
    const screen = await render(<Dialogs />);
    await expect.element(screen.getByRole("dialog", { name: "Details" })).toBeVisible();
    mouseBack();
    await expect.element(screen.getByRole("dialog", { name: "Busy" })).toBeVisible();
    mouseBack();
    await expect.element(screen.getByRole("dialog", { name: "Busy" })).toBeVisible();
    expect(below).not.toHaveBeenCalled();
  });
});
