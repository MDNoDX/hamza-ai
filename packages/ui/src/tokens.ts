/**
 * Typed mirror of tokens.css for use in TS (charts, canvas, inline calculations).
 * Values must match tokens.css exactly; `tokens.test.ts` enforces this.
 */
export const color = {
  bg: "#0a0c1b",
  bgElevated: "#10132a",
  surface: "#161a37",
  surfaceHover: "#1d2246",
  border: "#2a3060",
  borderStrong: "#3b4280",
  text: "#e9eaf7",
  textMuted: "#a3a6cc",
  textSubtle: "#8b8fb9",
  accent: "#8b7bff",
  accentStrong: "#a597ff",
  accentContrast: "#0a0c1b",
  info: "#5ea8ff",
  success: "#45d39a",
  warning: "#f4bb52",
  danger: "#ff7189",
  focus: "#a597ff",
} as const;

export const text = {
  xs: "12px",
  sm: "13px",
  md: "15px",
  lg: "18px",
  xl: "22px",
  "2xl": "28px",
  "3xl": "36px",
} as const;

export const space = {
  1: "4px",
  2: "8px",
  3: "12px",
  4: "16px",
  5: "20px",
  6: "24px",
  8: "32px",
  10: "40px",
  12: "48px",
  16: "64px",
} as const;

export const radius = {
  sm: "6px",
  md: "10px",
  lg: "14px",
  xl: "20px",
  full: "999px",
} as const;

export const duration = {
  fast: "120ms",
  base: "200ms",
  slow: "320ms",
} as const;

/** CSS custom property name for a token group/key, e.g. cssVar("color", "textMuted"). */
export function cssVar(group: "color" | "text" | "space" | "radius" | "duration", key: string): string {
  const kebab = key.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
  return `--hz-${group}-${kebab}`;
}

/** True when the user asked the OS to reduce motion. Safe outside the browser. */
export function prefersReducedMotion(): boolean {
  return typeof window !== "undefined" && typeof window.matchMedia === "function"
    ? window.matchMedia("(prefers-reduced-motion: reduce)").matches
    : false;
}
