import { describe, expect, it } from "vitest";
import { applyMotionPreference, readMotionPreference } from "./motion";

describe("motion preference", () => {
  it("defaults to following the system", () => {
    expect(readMotionPreference({ getItem: () => null })).toBe("system");
    expect(readMotionPreference({ getItem: () => "garbage" })).toBe("system");
  });

  it("reads a stored reduce preference and survives storage errors", () => {
    expect(readMotionPreference({ getItem: () => "reduce" })).toBe("reduce");
    expect(
      readMotionPreference({
        getItem: () => {
          throw new Error("denied");
        },
      }),
    ).toBe("system");
  });

  it("toggles data-motion on the root element", () => {
    const root = document.createElement("html");
    applyMotionPreference("reduce", root);
    expect(root.dataset.motion).toBe("reduce");
    applyMotionPreference("system", root);
    expect(root.dataset.motion).toBeUndefined();
  });
});
