// @vitest-environment node
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { en, uz } from "./i18n";
import { ALL_DESTINATIONS, DESTINATIONS, SECTIONS, isDestinationId, sectionOf } from "./navigation";

const catalog = readFileSync(
  fileURLToPath(new URL("../../../crates/hamza-tools/src/catalog.rs", import.meta.url)),
  "utf8",
);
const registryIds = new Set(
  [...catalog.matchAll(/id: "([a-z0-9_.]+)"\.into\(\)|planned\(\s*"([a-z0-9_.]+)"/g)].map((m) => m[1] ?? m[2]),
);

describe("navigation model", () => {
  it("has the 7 primary sections in rail order", () => {
    expect(SECTIONS.map((s) => s.id)).toEqual(["home", "ask", "tasks", "studio", "mac", "projects", "settings"]);
    for (const s of SECTIONS) {
      expect(uz.nav.sections[s.id]).toBeTruthy();
      expect(en.nav.sections[s.id]).toBeTruthy();
    }
  });

  it("covers the 23 destinations from spec §45 (plus Reminders) exactly once each", () => {
    expect(ALL_DESTINATIONS).toHaveLength(24);
    const inSections = SECTIONS.flatMap((s) => s.destinations);
    expect(new Set(inSections).size).toBe(24);
    expect(inSections.sort()).toEqual(ALL_DESTINATIONS.map((d) => d.id).sort());
    // Every destination has a title and summary in both languages.
    for (const d of ALL_DESTINATIONS) {
      expect(uz.destinations[d.id].title).toBeTruthy();
      expect(en.destinations[d.id].summary).toBeTruthy();
    }
  });

  it("puts each destination in the section it declares", () => {
    for (const d of ALL_DESTINATIONS) expect(sectionOf(d.id).destinations).toContain(d.id);
  });

  it("links destinations only to capability ids that exist in the Rust registry", () => {
    expect(registryIds.size).toBeGreaterThan(10);
    for (const d of ALL_DESTINATIONS) {
      for (const id of d.capabilities) expect(registryIds, `${d.id} → ${id}`).toContain(id);
    }
  });

  it("gives every destination except Home and Settings a backing capability", () => {
    const without = ALL_DESTINATIONS.filter((d) => d.capabilities.length === 0).map((d) => d.id);
    expect(without.sort()).toEqual(["home", "settings"]);
  });

  it("validates destination ids", () => {
    expect(isDestinationId("storage")).toBe(true);
    expect(isDestinationId("toString")).toBe(false);
    expect(isDestinationId("")).toBe(false);
    expect(DESTINATIONS.storage.section).toBe("mac");
  });
});
