import { afterEach, expect, it, vi } from "vitest";
import { render } from "vitest-browser-react";
import { limitContextMenu } from "./contextMenu";

let undo: () => void = () => undefined;
afterEach(() => {
  undo();
});

const own = vi.fn();

/** Whether a right-click on each element opens the menu of the webview. */
async function menus(development: boolean) {
  undo = limitContextMenu(development);
  const { container } = await render(
    <>
      <p>Text</p>
      <button type="button" onContextMenu={own}>
        <span>Own action</span>
      </button>
      <input type="checkbox" aria-label="Checkbox" />
      <input aria-label="Plain" />
      <input type="search" aria-label="Search" />
      <input type="number" aria-label="Number" />
      <textarea aria-label="Note" />
    </>,
  );
  const opens = (selector: string) =>
    container.querySelector(selector)?.dispatchEvent(new MouseEvent("contextmenu", { button: 2, bubbles: true, cancelable: true }));
  return {
    text: opens("p"),
    own: opens("span"),
    checkbox: opens("[type=checkbox]"),
    plain: opens("[aria-label=Plain]"),
    search: opens("[type=search]"),
    number: opens("[type=number]"),
    note: opens("textarea"),
  };
}

it("opens the menu only in text fields, and leaves an element its own right-click action", async () => {
  own.mockClear();
  expect(await menus(false)).toEqual({ text: false, own: false, checkbox: false, plain: true, search: true, number: true, note: true });
  expect(own).toHaveBeenCalledTimes(1);
});

it("opens the menu everywhere in development", async () => {
  expect(Object.values(await menus(true)).every(Boolean)).toBe(true);
});
