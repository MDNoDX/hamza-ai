import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { formatClock, formatLongDate, greetingPeriod, timeZoneLabel, useNow } from "./clock";

describe("greetingPeriod", () => {
  it("follows the hour of day", () => {
    expect(greetingPeriod(3)).toBe("night");
    expect(greetingPeriod(9)).toBe("morning");
    expect(greetingPeriod(14)).toBe("afternoon");
    expect(greetingPeriod(21)).toBe("evening");
  });
});

describe("formatting", () => {
  const date = new Date(2026, 11, 6, 9, 5, 7);
  it("formats time and zero-padded seconds", () => {
    expect(formatClock(date, "en-GB").seconds).toBe("07");
    expect(formatClock(date, "en-US").time).toBe("9:05 AM");
  });
  it("formats a long date", () => {
    expect(formatLongDate(date, "en-US")).toBe("Sunday, December 6, 2026");
    expect(formatLongDate(date, "uz-Latn-UZ")).toBe("2026-yil 6-dekabr, yakshanba");
  });
  it("names the system time zone", () => {
    expect(timeZoneLabel(date, "en-US")).toContain(Intl.DateTimeFormat().resolvedOptions().timeZone);
  });
});

describe("useNow", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 11, 6, 10, 0, 0, 500));
  });
  afterEach(() => vi.useRealTimers());

  it("returns the system time and ticks on second boundaries", () => {
    const { result } = renderHook(() => useNow("second"));
    expect(result.current.getSeconds()).toBe(0);
    act(() => {
      vi.advanceTimersByTime(600);
    });
    expect(result.current.getSeconds()).toBe(1);
    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(result.current.getSeconds()).toBe(2);
  });
});
