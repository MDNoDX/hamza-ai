// @vitest-environment node
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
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
    expect(SECTIONS.map((s) => s.title)).toEqual(["Home", "Ask", "Tasks", "Studio", "Mac", "Projects", "Settings"]);
  });

  it("covers the 23 destinations from spec §45 exactly once each", () => {
    expect(ALL_DESTINATIONS).toHaveLength(23);
    const inSections = SECTIONS.flatMap((s) => s.destinations);
    expect(new Set(inSections).size).toBe(23);
    expect(inSections.sort()).toEqual(ALL_DESTINATIONS.map((d) => d.id).sort());
    expect(ALL_DESTINATIONS.map((d) => d.title).sort()).toEqual(
      [
        "Home", "Ask HAMZA", "Live Voice", "Mac Control", "Storage", "Files", "Applications", "Browser",
        "Creative Studio", "Image", "GIF", "Video", "Audio", "Documents", "Projects", "Research",
        "Integrations", "Tasks", "Memory", "Skills", "Activity", "AI Models", "Settings",
      ].sort(),
    );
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
