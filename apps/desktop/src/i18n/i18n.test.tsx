import { act, cleanup, render, renderHook, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createI18n, I18nProvider, interpolate, readStoredLocale, resolveIntlLocale, useI18n } from "./index";

beforeEach(() => {
  window.localStorage.clear();
  document.documentElement.lang = "";
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("createI18n", () => {
  it("interpolates {params} and leaves unknown placeholders visible", () => {
    expect(interpolate("a {x} b {y}", { x: 1 })).toBe("a 1 b {y}");
    expect(createI18n("uz").t("nav.sectionPages", { section: "Mac" })).toBe("Mac sahifalari");
    expect(createI18n("en").t("nav.sectionPages", { section: "Mac" })).toBe("Mac pages");
  });

  it("returns null for unknown dynamic keys and falls back for capability text", () => {
    const i18n = createI18n("uz");
    expect(i18n.tryT("capabilities.nope.title")).toBeNull();
    expect(i18n.tryT("capabilities.chat")).toBeNull(); // a branch, not a string
    expect(i18n.capabilityTitle("nope.nope", "Raw title")).toBe("Raw title");
    expect(i18n.capabilityTitle("chat.cloud", "Raw title")).toBe("Bulut modeli bilan suhbat");
  });

  it("chooses plural categories with Intl.PluralRules", () => {
    const en = createI18n("en");
    expect(en.plural("home.activity.records", 1)).toBe("1 append-only record");
    expect(en.plural("home.activity.records", 5)).toBe("5 append-only records");
    expect(en.plural("activity.summary", 2, { recent: 2 })).toBe("2 records in total · showing the 2 most recent");
    expect(createI18n("uz").plural("home.activity.records", 1)).toBe("1 ta oʻzgarmas yozuv");
  });

  it("maps error codes to localized messages with an unknown fallback", () => {
    const i18n = createI18n("uz");
    expect(i18n.errorMessage("rate_limited")).toBe(i18n.t("errors.rate_limited"));
    expect(i18n.errorMessage("something_new")).toBe(i18n.t("errors.unknown"));
  });

  it("formats dates, numbers and relative times in both locales", () => {
    const date = new Date(2026, 11, 6, 9, 5, 7);
    const uz = createI18n("uz");
    const en = createI18n("en");
    expect(uz.intlLocale).toBe("uz-Latn-UZ"); // Node/ICU ships Uzbek data; see hand-over note.
    expect(en.formatDate(date)).toBe("Dec 6, 2026, 9:05 AM");
    expect(uz.formatDate(date)).toBe("6-dek, 2026, 09:05");
    expect(uz.formatDate(date, { weekday: "short", hour: "2-digit" })).toBe("yak, 6-dek, 09:05");
    expect(en.formatTime(date)).toBe("9:05 AM");
    expect(uz.formatTime(date)).toBe("09:05");
    expect(en.formatNumber(1234567.5)).toBe("1,234,567.5");
    expect(uz.formatNumber(1234567.5)).toMatch(/^1\s234\s567,5$/u);
    const now = new Date(2026, 11, 6, 12, 0, 0);
    expect(en.formatRelative(new Date(2026, 11, 6, 11, 57, 0), now)).toBe("3 minutes ago");
    expect(uz.formatRelative(new Date(2026, 11, 6, 11, 57, 0), now)).toMatch(/3/);
  });

  it("falls back to en-US formatting when the runtime has no Uzbek Intl data", () => {
    vi.spyOn(Intl.DateTimeFormat, "supportedLocalesOf").mockReturnValue([]);
    expect(resolveIntlLocale("uz")).toBe("en-US");
  });

  it("formats rich messages with node params", () => {
    const { container } = render(<p>{createI18n("en").rich("coreNotice.notConnectedBody", { subject: "chat", command: <code>x</code> })}</p>);
    expect(container.querySelector("code")?.textContent).toBe("x");
    expect(container.textContent).toContain("data about chat");
  });
});

describe("I18nProvider", () => {
  const wrapper = ({ children }: { children: ReactNode }) => <I18nProvider>{children}</I18nProvider>;

  it("defaults to uz on a fresh profile and sets <html lang>", () => {
    const { result } = renderHook(() => useI18n(), { wrapper });
    expect(result.current.locale).toBe("uz");
    expect(document.documentElement.lang).toBe("uz");
  });

  it("persists the locale under hamza.locale and re-renders", () => {
    const { result } = renderHook(() => useI18n(), { wrapper });
    act(() => result.current.setLocale("en"));
    expect(result.current.t("nav.primary")).toBe("Primary");
    expect(window.localStorage.getItem("hamza.locale")).toBe("en");
    expect(document.documentElement.lang).toBe("en");
  });

  it("ignores invalid stored values and survives broken storage", () => {
    window.localStorage.setItem("hamza.locale", "fr");
    expect(readStoredLocale()).toBe("uz");
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("denied");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("denied");
    });
    const { result } = renderHook(() => useI18n(), { wrapper });
    expect(result.current.locale).toBe("uz");
    act(() => result.current.setLocale("en"));
    expect(result.current.locale).toBe("en");
  });

  it("works without a provider (Uzbek default)", () => {
    function Probe() {
      return <span>{useI18n().t("nav.primary")}</span>;
    }
    render(<Probe />);
    expect(screen.getByText("Asosiy")).toBeTruthy();
  });
});
