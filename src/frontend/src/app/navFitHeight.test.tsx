import { afterEach, expect, it } from "vitest";
import { cleanup, render } from "vitest-browser-react";
import { navFitHeight } from "./navFitHeight";

afterEach(async () => {
  await cleanup();
});

/** A navigation squeezed into 300 px, laid out like the main one: a header, a scrolling list, a growing toggle and a footer. */
function Nav({ listHeight }: { listHeight: number }) {
  return (
    <div style={{ position: "fixed", top: 40, left: 0, height: 300, display: "flex" }}>
      <nav aria-label="Main" style={{ display: "flex", flexDirection: "column", gap: 16, padding: 8 }}>
        <div style={{ height: 52, flexShrink: 0 }} />
        <ul style={{ minHeight: 0, overflowY: "auto", margin: 0, padding: 0 }}>
          <li style={{ height: listHeight, listStyle: "none" }} />
        </ul>
        <button type="button" aria-label="Toggle" style={{ flexGrow: 1, minHeight: 32 }} />
        <div style={{ position: "absolute", height: 20 }} />
        <ul style={{ height: 90, flexShrink: 0, margin: 0, padding: 0 }} />
      </nav>
    </div>
  );
}

const nav = () => document.querySelector<HTMLElement>('nav[aria-label="Main"]');

it("counts the whole list while it scrolls, and the growing toggle at its minimum", async () => {
  await render(<Nav listHeight={346} />);
  const el = nav();
  if (!el) throw new Error("no nav");
  // 40 down, 8 + 8 padding, 52 + 346 + 32 + 90, three gaps of 16, one pixel for rounding.
  expect(navFitHeight(el)).toBe(40 + 16 + 520 + 48 + 1);
});

it("does not grow with a window that is already taller than it needs", async () => {
  await render(<Nav listHeight={20} />);
  const el = nav();
  if (!el) throw new Error("no nav");
  expect(navFitHeight(el)).toBe(40 + 16 + (52 + 20 + 32 + 90) + 48 + 1);
});
