import { expect, it } from "vitest";
import { render } from "vitest-browser-react";
import { ChangeBadge, recentChangeOf } from "./ItemCard";

it("shows how much an item changed, and no amount when the total stayed the same", async () => {
  const screen = await render(
    <>
      <ChangeBadge recent={recentChangeOf({ delta: -2, last_changed: 400 }, 1000)} />
      <ChangeBadge recent={recentChangeOf({ delta: 0, last_changed: 700 }, 1000)} />
      <ChangeBadge recent={recentChangeOf(undefined, 1000)} />
    </>,
  );
  await expect.element(screen.getByText("−2 · 10m")).toBeVisible();
  await expect.element(screen.getByText("Changed · 5m")).toBeVisible();
});
