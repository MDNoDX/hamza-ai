/**
 * Uzbek dates in our own words: Chromium (the Windows webview) has no Uzbek month or weekday
 * names and would print "2026 M12 25, Fri".
 */
const MONTHS = ["yanvar", "fevral", "mart", "aprel", "may", "iyun", "iyul", "avgust", "sentabr", "oktabr", "noyabr", "dekabr"];
const WEEKDAYS = ["yakshanba", "dushanba", "seshanba", "chorshanba", "payshanba", "juma", "shanba"];

const two = (n: number) => String(n).padStart(2, "0");

export const uzTime = (d: Date): string => `${two(d.getHours())}:${two(d.getMinutes())}`;

/** "2026-yil 25-dekabr" */
export const uzDay = (d: Date): string => `${d.getFullYear()}-yil ${d.getDate()}-${MONTHS[d.getMonth()]}`;

/** "2026-yil 25-dekabr, juma" */
export const uzLongDate = (d: Date): string => `${uzDay(d)}, ${WEEKDAYS[d.getDay()]}`;

/** Short forms: "25-dek, 2026, 17:05" or, with a weekday, "jum, 25-dek, 17:05". */
export function uzDate(d: Date, options: Intl.DateTimeFormatOptions): string {
  const day = `${d.getDate()}-${(MONTHS[d.getMonth()] ?? "").slice(0, 3)}`;
  const parts = options.weekday ? [(WEEKDAYS[d.getDay()] ?? "").slice(0, 3), day] : [day, String(d.getFullYear())];
  if (options.timeStyle || options.hour) parts.push(uzTime(d));
  return parts.join(", ");
}
