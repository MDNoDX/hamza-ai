import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { hrefFor, parseHash, useRoute } from "./router";

afterEach(() => {
  window.location.hash = "";
});

describe("parseHash", () => {
  it("reads known destinations", () => {
    expect(parseHash("#/storage")).toBe("storage");
    expect(parseHash("#storage")).toBe("storage");
    expect(parseHash("#/ask?x=1")).toBe("ask");
  });

  it("falls back to home for empty or unknown hashes", () => {
    expect(parseHash("")).toBe("home");
    expect(parseHash("#/")).toBe("home");
    expect(parseHash("#/nope")).toBe("home");
    expect(parseHash("#/__proto__")).toBe("home");
  });

  it("round-trips with hrefFor", () => {
    expect(parseHash(hrefFor("models"))).toBe("models");
  });
});

describe("useRoute", () => {
  it("follows hash changes and navigates", async () => {
    const { result } = renderHook(() => useRoute());
    expect(result.current[0]).toBe("home");
    await act(async () => {
      result.current[1]("gif");
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    });
    expect(window.location.hash).toBe("#/gif");
    expect(result.current[0]).toBe("gif");
  });
});
