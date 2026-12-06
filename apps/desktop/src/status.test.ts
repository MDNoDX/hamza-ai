import { describe, expect, it } from "vitest";
import { presentStatus } from "./status";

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
