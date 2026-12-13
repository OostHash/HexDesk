import { expect, test } from "vitest";
import { CREDITS, creditsIcon, creditsStyleFrom, matchesCredits, nameCredits } from "../../src/domain/credits.ts";

const items = [
  { unique_name: "/Res/Ferrite", name: "Ferrite" },
  { unique_name: CREDITS, name: "Credits" },
];

test("an unknown or missing setting shows Credits", () => {
  expect(creditsStyleFrom("bits")).toBe("bits");
  expect(creditsStyleFrom("toString")).toBe("credits");
  expect(creditsStyleFrom(undefined)).toBe("credits");
});

test("only Credits get the chosen name", () => {
  expect(nameCredits(items, "Höllars").map((i) => i.name)).toEqual(["Ferrite", "Höllars"]);
  expect(nameCredits(items, "Credits")).toBe(items);
  const without = items.slice(0, 1);
  expect(nameCredits(without, "Bits")).toBe(without);
});

test("only the Credits icon is swapped", () => {
  expect(creditsIcon("http://127.0.0.1:5000/icon/_currency/Credits", "bits")).toBe("http://127.0.0.1:5000/icon/_currency/Bits");
  expect(creditsIcon("http://127.0.0.1:5000/icon/_currency/Credits", "credits")).toBe("http://127.0.0.1:5000/icon/_currency/Credits");
  expect(creditsIcon("http://127.0.0.1:5000/icon/_currency/Endo", "bits")).toBe("http://127.0.0.1:5000/icon/_currency/Endo");
});

test("a search matches any name of Credits", () => {
  for (const q of ["credit", "höllars", "hollars", "bits"]) expect(matchesCredits(q), q).toBe(true);
  expect(matchesCredits("endo")).toBe(false);
});
