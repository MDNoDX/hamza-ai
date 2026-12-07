import { describe, expect, it } from "vitest";
import { createI18n, uz } from "./i18n";
import { combinedStatus, presentChain, countStatuses, groupByPlannedPhase, presentStatus } from "./status";

const i18n = createI18n("uz");
const t = i18n.t;

describe("presentStatus", () => {
  it("only 'available' is presented as available", () => {
    expect(presentStatus({ status: "available" }, null, i18n)).toEqual({
      tone: "available",
      label: uz.status.available,
      detail: null,
    });
  });

  it("missing dependencies show as not connected with the exact dependency", () => {
    const p = presentStatus({ status: "missing", missing: [{ kind: "api_key", provider: "anthropic" }] }, null, i18n);
    expect(p.tone).toBe("missing");
    expect(p.label).toBe(uz.status.missing);
    expect(p.detail).toBe(t("status.needs", { list: t("dependency.api_key", { provider: "anthropic" }) }));
  });

  it("localizes every dependency kind", () => {
    expect(i18n.formatDependency({ kind: "binary", name: "ollama" })).toBe(t("dependency.binary", { name: "ollama" }));
    expect(i18n.formatDependency({ kind: "worker", name: "node-playwright" })).toContain("node-playwright");
    expect(i18n.formatDependency({ kind: "permission", name: "Accessibility" })).toContain("Accessibility");
    expect(i18n.formatDependency({ kind: "model", id: "qwen3:8b" })).toContain("qwen3:8b");
  });

  it("planned capabilities name their phase and never look available", () => {
    const p = presentStatus({ status: "planned", phase: 4, missing: [] }, null, i18n);
    expect(p.tone).toBe("planned");
    expect(p.label).toBe(t("status.planned", { phase: 4 }));
    expect(p.detail).toBeNull();
  });

  it("blocked capabilities show the localized reason when the catalog has one, else the raw text", () => {
    const raw = { status: "blocked" as const, reason: "Not usable within 16 GB" };
    expect(presentStatus(raw, { id: "video.generate" }, i18n)).toEqual({
      tone: "blocked",
      label: uz.status.blocked,
      detail: uz.capabilities.video.generate.reason,
    });
    expect(presentStatus(raw, { id: "x.unknown" }, i18n).detail).toBe("Not usable within 16 GB");
  });
});

describe("registry summaries", () => {
  const planned = (phase: number) => ({ status: "planned" as const, phase, missing: [] });
  it("counts statuses", () => {
    expect(
      countStatuses([{ status: "available" }, planned(4), planned(5), { status: "blocked", reason: "x" }]),
    ).toEqual({ available: 1, missing: 0, planned: 2, blocked: 1, total: 4 });
  });

  it("groups planned items by phase, ascending, skipping others", () => {
    const groups = groupByPlannedPhase([
      { id: "b", status: planned(5) },
      { id: "a", status: planned(4) },
      { id: "c", status: planned(5) },
      { id: "d", status: { status: "available" as const } },
    ]);
    expect(groups.map((g) => [g.phase, g.items.map((i) => i.id)])).toEqual([
      [4, ["a"]],
      [5, ["b", "c"]],
    ]);
  });

  it("combines statuses without ever upgrading planned to available", () => {
    expect(combinedStatus([])).toBeNull();
    expect(combinedStatus([planned(9), planned(4)])).toEqual(planned(4));
    expect(combinedStatus([planned(4), { status: "blocked", reason: "r" }])).toEqual(planned(4));
    expect(combinedStatus([{ status: "blocked", reason: "r" }])).toEqual({ status: "blocked", reason: "r" });
    expect(combinedStatus([planned(4), { status: "available" }])).toEqual({ status: "available" });
  });
});

describe("presentChain", () => {
  it("only a verified, anchored chain is healthy; every other state has a localized label", () => {
    expect(presentChain({ state: "valid" }, i18n)).toEqual({ tone: "available", label: uz.audit.chain.valid });
    const states = [
      { state: "broken", at_seq: 3 },
      { state: "truncated", anchored_seq: 9, last_seq: 4 },
      { state: "anchor_mismatch", at_seq: 2 },
      { state: "anchor_missing", records: 5 },
    ] as const;
    for (const chain of states) {
      const p = presentChain(chain, i18n);
      expect(p.tone).toBe("blocked");
      expect(p.label).not.toContain("{");
    }
    expect(presentChain({ state: "anchor_unavailable" }, i18n).tone).toBe("missing");
  });
});
