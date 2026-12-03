import { expect, it } from "vitest";
import { imageSources } from "./catalog";

it("an item's icon comes from the local image server by its unique name", () => {
  expect(imageSources("/Lotus/Weapons/Tenno/Aeolak", "http://127.0.0.1:5000")).toEqual(["http://127.0.0.1:5000/icon/Lotus/Weapons/Tenno/Aeolak"]);
  expect(imageSources("/_currency/Platinum", "http://127.0.0.1:5000")).toEqual(["http://127.0.0.1:5000/icon/_currency/Platinum"]);
});

it("without a server or an item the fallback shows", () => {
  expect(imageSources("/Lotus/Weapons/Tenno/Aeolak", undefined)).toEqual([]);
  expect(imageSources(null, "http://127.0.0.1:5000")).toEqual([]);
});
