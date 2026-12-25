import { describe, expect, it } from "vitest";
import { en, uz } from "./i18n";
import { catalogForPlatform, forPlatform, hasShortcutKey } from "./platform";

const texts = (node: unknown): string[] =>
  typeof node === "string" ? [node] : typeof node === "object" && node !== null ? Object.values(node).flatMap(texts) : [];
const MAC_ONLY = /\bMac|macOS|Finder|Keychain|brew\b|⌘|⌥|Xcode|DerivedData|Library\/|Trash|menu bar|menyu satr/;

describe("platform wording", () => {
  it("leaves the catalogs alone on macOS", () => {
    expect(catalogForPlatform(uz, "uz", false)).toBe(uz);
  });

  it("leaves no macOS word on Windows and keeps every placeholder", () => {
    for (const [locale, catalog] of [["uz", uz], ["en", en]] as const) {
      const before = texts(catalog);
      const after = texts(catalogForPlatform(catalog, locale, true));
      // The Xcode folders are never listed on Windows, so their names may stay.
      expect(after.filter((s) => MAC_ONLY.test(s) && !s.startsWith("Xcode "))).toEqual([]);
      const names = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort();
      expect(after.map(names)).toEqual(before.map(names));
    }
  });

  it("keeps Uzbek suffixes", () => {
    const w = (s: string) => forPlatform(s, "uz", true);
    expect(w("Faqat shu Macʼda")).toBe("Faqat shu kompyuterda");
    expect(w("Mac koʻrsatkichlari")).toBe("Kompyuter koʻrsatkichlari");
    expect(w("Kalit faqat macOS Keychainʼda saqlanadi.")).toBe("Kalit faqat Windows kalitlar omborida saqlanadi.");
  });

  it("uses Ctrl on Windows and ⌘ on macOS", () => {
    const ctrl = { ctrlKey: true, metaKey: false };
    const cmd = { ctrlKey: false, metaKey: true };
    expect([hasShortcutKey(ctrl, true), hasShortcutKey(cmd, true)]).toEqual([true, false]);
    expect([hasShortcutKey(ctrl, false), hasShortcutKey(cmd, false)]).toEqual([false, true]);
  });
});
