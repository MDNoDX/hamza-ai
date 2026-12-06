import { describe, expect, it } from "vitest";
import { combinedStatus, countStatuses, groupByPlannedPhase, presentStatus } from "./status";

describe("presentStatus", () => {
  it("only 'available' is presented as available", () => {
    expect(presentStatus({ status: "available" })).toEqual({ tone: "available", label: "Available", detail: null });
  });

  it("missing dependencies show as not connected with the exact dependency", () => {
    const p = presentStatus({ status: "missing", missing: ["anthropic API key"] });
    expect(p.tone).toBe("missing");
    expect(p.label).toBe("Not connected");
    expect(p.detail).toBe("Needs anthropic API key");
  });

  it("planned capabilities name their phase and never look available", () => {
    const p = presentStatus({ status: "planned", phase: 4, missing: [] });
    expect(p.tone).toBe("planned");
    expect(p.label).toBe("Planned · Phase 4");
    expect(p.detail).toBeNull();
  });

  it("blocked capabilities show the reason", () => {
    const p = presentStatus({ status: "blocked", reason: "Not usable within 16 GB" });
    expect(p).toEqual({ tone: "blocked", label: "Unavailable", detail: "Not usable within 16 GB" });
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
