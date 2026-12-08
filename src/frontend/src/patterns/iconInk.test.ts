import { afterEach, expect, it } from "vitest";
import { themes } from "../theme/tokens";
import { readIconInk, withInk } from "./iconInk";

afterEach(() => {
  document.documentElement.style.removeProperty("--hex-text");
});

it("asks the image server to draw glyphs in the ink", () => {
  expect(withInk("http://127.0.0.1:5000/icon/Lotus/Sigil", "1f2328")).toBe("http://127.0.0.1:5000/icon/Lotus/Sigil?ink=1f2328");
  expect(withInk("http://127.0.0.1:5000/icon/Lotus/Sigil", undefined)).toBe("http://127.0.0.1:5000/icon/Lotus/Sigil");
  expect(withInk("/logo.png", "1f2328")).toBe("/logo.png");
});

it("reads the page's text colour as six hex digits", () => {
  document.documentElement.style.setProperty("--hex-text", themes.light.text.toUpperCase());
  expect(readIconInk()).toBe(themes.light.text.slice(1).toLowerCase());
  document.documentElement.style.setProperty("--hex-text", "color-mix(in oklab, red, blue)");
  expect(readIconInk()).toBeUndefined();
});
