import { useEffect, useState } from "react";
import { uzLongDate, uzTime } from "./i18n/uzDate";

/**
 * Current system time, re-rendered on each second (or minute) boundary. The value always
 * comes from the OS clock via `Date`; nothing is simulated.
 */
export function useNow(granularity: "second" | "minute" = "second"): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const step = granularity === "second" ? 1000 : 60_000;
    let timer: ReturnType<typeof setTimeout>;
    const schedule = () => {
      const current = Date.now();
      timer = setTimeout(() => {
        setNow(new Date());
        schedule();
      }, step - (current % step) + 5);
    };
    schedule();
    return () => clearTimeout(timer);
  }, [granularity]);
  return now;
}

export type GreetingPeriod = "night" | "morning" | "afternoon" | "evening";

/** Part of the day for a local hour; the words come from the catalog (`clock.greeting.*`). */
export function greetingPeriod(hour: number): GreetingPeriod {
  if (hour < 5) return "night";
  if (hour < 12) return "morning";
  if (hour < 18) return "afternoon";
  return "evening";
}

const isUzbek = (locale?: string) => locale?.startsWith("uz") ?? false;

/** `locale` undefined = the system locale of the webview. */
export function formatClock(date: Date, locale?: string): { time: string; seconds: string } {
  const time = isUzbek(locale) ? uzTime(date) : new Intl.DateTimeFormat(locale, { hour: "numeric", minute: "2-digit" }).format(date);
  const seconds = String(date.getSeconds()).padStart(2, "0");
  return { time, seconds };
}

export function formatLongDate(date: Date, locale?: string): string {
  if (isUzbek(locale)) return uzLongDate(date);
  return new Intl.DateTimeFormat(locale, { weekday: "long", day: "numeric", month: "long", year: "numeric" }).format(
    date,
  );
}

export function timeZoneLabel(date: Date, locale?: string): string {
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const offset = new Intl.DateTimeFormat(locale, { timeZoneName: "shortOffset" })
    .formatToParts(date)
    .find((p) => p.type === "timeZoneName")?.value;
  return offset ? `${zone} · ${offset}` : zone;
}
