import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { generatedFiles } from "../../src/theme/build.ts";
import { contrast } from "../../src/theme/contrast.ts";
import { customAccent } from "../../src/theme/customAccent.ts";
import {
  accentPresets,
  contrastPairs,
  DEFAULT_THEME,
  cvdHighContrastThemes,
  cvdThemes,
  highContrastThemes,
  semanticTokens,
  themes,
  type ThemeName,
  type ThemeTokens,
} from "../../src/theme/tokens.ts";

/** Resolves a token to a hex colour, following var(--hex-x) references within the theme. */
function resolveHex(theme: ThemeTokens, token: string, seen = new Set<string>()): string {
  if (seen.has(token)) throw new Error(`token cycle at ${token}`);
  seen.add(token);
  const value = (theme as Record<string, string | undefined>)[token];
  if (value === undefined) throw new Error(`unknown token ${token}`);
  const ref = /^var\(--hex-([a-z0-9-]+)\)$/.exec(value);
  if (ref?.[1] !== undefined) return resolveHex(theme, ref[1], seen);
  if (!/^#[0-9a-f]{6}$/i.test(value)) throw new Error(`${token} is not a plain hex colour: ${value}`);
  return value;
}

/** Custom accent colours the derivation must keep readable. */
const CUSTOM_COLORS = ["#000000", "#ffffff", "#ff0000", "#ffff00", "#00ff00", "#00ffff", "#0000ff", "#ff00ff", "#808080", "#c1874a", "#123456"];

describe("contrast", () => {
  it("computes known ratios", () => {
    expect(contrast("#000000", "#ffffff")).toBeCloseTo(21, 5);
    expect(contrast("#777777", "#ffffff")).toBeCloseTo(4.48, 2);
  });

  // Every theme in normal and high contrast, each with and without the colour-blind palette.
  const sets = (Object.keys(themes) as ThemeName[]).flatMap((name) => [
    { name, high: false, theme: themes[name] },
    { name: `${name} + colour-blind palette`, high: false, theme: { ...themes[name], ...cvdThemes[name] } },
    { name: `${name} high contrast`, high: true, theme: highContrastThemes[name] },
    { name: `${name} high contrast + colour-blind palette`, high: true, theme: { ...highContrastThemes[name], ...cvdHighContrastThemes[name] } },
    // Custom accents from across the colour wheel, and black and white, as Settings derives them.
    ...CUSTOM_COLORS.map((color) => ({
      name: `${name} with the custom accent ${color}`,
      high: false,
      theme: { ...themes[name], accent: customAccent(color)[name] },
    })),
    // Every accent preset on normal contrast; high contrast keeps its own accent.
    ...Object.entries(accentPresets).map(([accent, perTheme]) => ({
      name: `${name} with the ${accent} accent`,
      high: false,
      theme: { ...themes[name], accent: perTheme[name] },
    })),
  ]);
  // High contrast: 7:1 for text, and borders that read as edges (WCAG 1.4.11).
  const pairsFor = (high: boolean) =>
    high
      ? [
          ...contrastPairs.map((p) => ({ ...p, min: p.min >= 4.5 ? 7 : p.min })),
          { fg: "border" as const, bg: "surface" as const, min: 3, why: "control edges" },
          { fg: "border" as const, bg: "bg" as const, min: 3, why: "control edges on the page" },
        ]
      : contrastPairs;
  for (const { name, high, theme } of sets) {
    describe(name, () => {
      for (const { fg, bg, min, why } of pairsFor(high)) {
        it(`${fg} on ${bg} ≥ ${String(min)}:1 (${why})`, () => {
          const ratio = contrast(resolveHex(theme, fg), resolveHex(theme, bg));
          expect(ratio, `${fg} on ${bg} is ${ratio.toFixed(2)}:1`).toBeGreaterThanOrEqual(min);
        });
      }
    });
  }
});

describe("themes", () => {
  it("define every semantic token", () => {
    for (const theme of [...Object.values(themes), ...Object.values(highContrastThemes)]) {
      expect(Object.keys(theme).sort()).toEqual([...semanticTokens].sort());
    }
  });
});

describe("main window", () => {
  it("paints the default theme's bg before the page loads", async () => {
    const conf = JSON.parse(await readFile(fileURLToPath(new URL("../../../backend/tauri.conf.json", import.meta.url)), "utf8")) as {
      app: { windows: { label: string; backgroundColor?: string }[] };
    };
    const main = conf.app.windows.find((w) => w.label === "main");
    expect(main?.backgroundColor?.toLowerCase()).toBe(themes[DEFAULT_THEME].bg.toLowerCase());
  });
});

describe("accent presets", () => {
  const css = generatedFiles["semantic.css"]();
  it("change only the accent, and only on normal contrast", () => {
    const blocks = [...css.matchAll(/^(\[[^{]*data-accent="([a-z]+)"[^{]*) \{\n([^}]*)\}/gm)].filter(([, , accent]) => accent !== "custom");
    expect(blocks.length).toBe((Object.keys(accentPresets).length - 1) * Object.keys(themes).length);
    for (const [, selector, , body] of blocks) {
      expect(selector).toContain('[data-resolved-contrast="normal"]');
      expect(body?.trim()).toMatch(/^--hex-accent: #[0-9a-f]{6};$/);
    }
  });
  it("take the custom accent from its variable per theme, only on normal contrast", () => {
    for (const name of Object.keys(themes)) {
      expect(css).toContain(
        `[data-resolved-theme="${name}"][data-resolved-contrast="normal"][data-accent="custom"] {\n  --hex-accent: var(--hex-custom-accent-${name});\n}`,
      );
    }
  });
  it("give every theme a swatch per preset", () => {
    for (const accent of Object.keys(accentPresets))
      expect(css.match(new RegExp(`--hex-swatch-${accent}:`, "g"))?.length).toBe(Object.keys(themes).length);
  });
});

describe("generated CSS", () => {
  const dir = new URL("../../src/theme/generated/", import.meta.url);
  for (const [file, render] of Object.entries(generatedFiles)) {
    it(`${file} is up to date (run pnpm tokens)`, async () => {
      const onDisk = await readFile(fileURLToPath(new URL(file, dir)), "utf8");
      expect(onDisk).toBe(render());
    });
  }
});
