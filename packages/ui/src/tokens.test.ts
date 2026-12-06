// @vitest-environment node
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { color, cssVar, duration, radius, space, text } from "./tokens";

const css = readFileSync(fileURLToPath(new URL("./tokens.css", import.meta.url)), "utf8");
const rootBlock = css.slice(css.indexOf(":root {"), css.indexOf("@media"));

function cssValue(name: string): string | undefined {
  const match = new RegExp(`${name}:\\s*([^;]+);`).exec(rootBlock);
  return match?.[1]?.trim();
}

describe("tokens.ts mirrors tokens.css", () => {
  const groups = { color, text, space, radius, duration } as const;
  for (const [group, values] of Object.entries(groups)) {
    for (const [key, value] of Object.entries(values)) {
      it(`${group}.${key}`, () => {
        expect(cssValue(cssVar(group as keyof typeof groups, key))).toBe(value);
      });
    }
  }
});

describe("reduced motion", () => {
  it("zeroes every duration token", () => {
    const media = css.slice(css.indexOf("@media (prefers-reduced-motion: reduce)"));
    for (const key of Object.keys(duration)) {
      expect(media).toContain(`${cssVar("duration", key)}: 0ms;`);
    }
  });
});

function luminance(hex: string): number {
  const channels = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const [r, g, b] = channels.map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)) as [
    number,
    number,
    number,
  ];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
  return (hi + 0.05) / (lo + 0.05);
}

describe("contrast (WCAG AA, 4.5:1)", () => {
  const foregrounds = ["text", "textMuted", "textSubtle", "accent", "success", "warning", "danger", "info"] as const;
  for (const fg of foregrounds) {
    for (const bg of ["bg", "bgElevated", "surface"] as const) {
      it(`${fg} on ${bg}`, () => {
        expect(contrast(color[fg], color[bg])).toBeGreaterThanOrEqual(4.5);
      });
    }
  }
  it("accent-contrast text on accent buttons", () => {
    expect(contrast(color.accentContrast, color.accent)).toBeGreaterThanOrEqual(4.5);
  });
});

describe("in-app reduced motion override", () => {
  it("zeroes every duration token under :root[data-motion=reduce]", () => {
    const block = css.slice(css.indexOf(':root[data-motion="reduce"]'));
    for (const key of Object.keys(duration)) {
      expect(block).toContain(`${cssVar("duration", key)}: 0ms;`);
    }
  });
});
