import { afterEach, beforeEach, describe, expect, it } from "vitest";
import "../theme/index.css";
import { accentPresets, cvdHighContrastThemes, highContrastThemes, themes } from "../theme/tokens";
import {
  availableChoices,
  customAccent,
  DENSITY_CHOICES,
  PREFERENCE_KEYS,
  getPreferences,
  parsePreferences,
  setPreferences,
  startPreferenceSync,
} from "./preferences";

const root = document.documentElement;

describe("preference store", () => {
  let stop: () => void = () => undefined;

  beforeEach(() => {
    localStorage.clear();
    stop = startPreferenceSync();
  });

  afterEach(() => {
    stop();
    setPreferences({ theme: "system", contrast: "system", cvd: false, density: "normal", accent: "amber", customAccent: null });
    localStorage.clear();
  });

  it("writes attributes to <html> and persists to localStorage", () => {
    setPreferences({ density: "comfortable", cvd: true, contrast: "high" });
    expect(root.getAttribute("data-density")).toBe("comfortable");
    expect(root.getAttribute("data-cvd")).toBe("on");
    expect(root.getAttribute("data-resolved-contrast")).toBe("high");
    expect(localStorage.getItem(PREFERENCE_KEYS.density)).toBe("comfortable");
    expect(localStorage.getItem(PREFERENCE_KEYS.cvd)).toBe("true");
    expect(getPreferences().density).toBe("comfortable");
  });

  it("renders the light theme and high contrast", () => {
    setPreferences({ theme: "light", contrast: "normal" });
    expect(root.getAttribute("data-resolved-theme")).toBe("light");
    expect(getComputedStyle(root).getPropertyValue("--hex-bg").trim()).toBe(themes.light.bg);
    setPreferences({ contrast: "high" });
    expect(root.getAttribute("data-resolved-contrast")).toBe("high");
    expect(getComputedStyle(root).getPropertyValue("--hex-text").trim()).toBe(highContrastThemes.light.text);
    setPreferences({ cvd: true });
    expect(getComputedStyle(root).getPropertyValue("--hex-success").trim()).toBe(cvdHighContrastThemes.light.success);
    setPreferences({ theme: "dark", contrast: "normal", cvd: false });
  });

  it("applies semantic tokens through the resolved theme", () => {
    setPreferences({ theme: "dark" });
    const bg = getComputedStyle(root).getPropertyValue("--hex-bg").trim();
    expect(bg).toBe(themes.dark.bg);
  });
});

describe("available choices", () => {
  it("offers only what has a token set", () => {
    expect(availableChoices(["dark"], [])).toEqual({ themes: ["dark"], contrasts: ["normal"] });
    expect(availableChoices(["dark", "light"], [])).toEqual({ themes: ["system", "dark", "light"], contrasts: ["normal"] });
    expect(availableChoices(["dark", "light"], ["dark"]).contrasts).toEqual(["normal"]);
    expect(availableChoices(["dark", "light"], ["dark", "light"]).contrasts).toEqual(["system", "normal", "high"]);
  });
  it("matches the sets that exist now", () => {
    expect(availableChoices()).toEqual({ themes: ["system", "dark", "light"], contrasts: ["system", "normal", "high"] });
  });
});

describe("density", () => {
  it("offers Normal and Comfortable", () => {
    expect(DENSITY_CHOICES).toEqual(["normal", "comfortable"]);
  });
  it("starts a stored density that is no longer offered on Normal", () => {
    const prefs = parsePreferences((key) => (key === PREFERENCE_KEYS.density ? "compact" : null));
    expect(prefs.density).toBe("normal");
  });
});

describe("custom accent", () => {
  // A light-theme preset value: too dark for the dark theme, so it gets adjusted there.
  const COLOR = accentPresets.steel.light;
  let stop: () => void = () => undefined;
  beforeEach(() => {
    stop = startPreferenceSync();
  });
  afterEach(() => {
    stop();
    setPreferences({ accent: "amber", customAccent: null });
    localStorage.clear();
  });

  it("stores the colour with its value per theme and sets them on <html>", () => {
    setPreferences({ accent: "custom", customAccent: COLOR });
    const derived = customAccent(COLOR);
    expect(root.getAttribute("data-accent")).toBe("custom");
    expect(root.style.getPropertyValue("--hex-custom-accent-dark")).toBe(derived.dark);
    expect(root.style.getPropertyValue("--hex-custom-accent-light")).toBe(derived.light);
    expect(JSON.parse(localStorage.getItem(PREFERENCE_KEYS.customAccent) ?? "null")).toEqual(derived);
    expect(getComputedStyle(root).getPropertyValue("--hex-accent").trim()).toBe(
      root.getAttribute("data-resolved-theme") === "light" ? derived.light : derived.dark,
    );
  });

  it("keeps the colour but drops its variables when a preset is picked", () => {
    setPreferences({ accent: "custom", customAccent: COLOR });
    setPreferences({ accent: "teal" });
    expect(root.style.getPropertyValue("--hex-custom-accent-dark")).toBe("");
    expect(getPreferences().customAccent).toBe(COLOR);
    expect(parsePreferences((key) => localStorage.getItem(key)).customAccent).toBe(COLOR);
  });

  it("falls back to the default accent without a valid stored colour", () => {
    const read = (stored: Record<string, string>) => parsePreferences((key) => stored[key] ?? null);
    expect(read({ [PREFERENCE_KEYS.accent]: "custom" }).accent).toBe("amber");
    expect(read({ [PREFERENCE_KEYS.accent]: "custom", [PREFERENCE_KEYS.customAccent]: '{"color":"red"}' }).accent).toBe("amber");
    expect(read({ [PREFERENCE_KEYS.accent]: "custom", [PREFERENCE_KEYS.customAccent]: JSON.stringify({ color: COLOR }) }).accent).toBe("custom");
  });
});
