/**
 * HAMZA i18n. Add a message: put the key in `uz.ts` (source of truth) and the same key in
 * `en.ts` (a missing key is a compile error), then `const { t } = useI18n(); t("section.key")`.
 */
import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { createI18n, isLocale, type I18n } from "./core";
import { DEFAULT_LOCALE, LOCALE_STORAGE_KEY, type Locale } from "./types";

export { createI18n, isLocale, CATALOGS, placeholders, lookup, interpolate, resolveIntlLocale } from "./core";
export type { I18n } from "./core";
export { uz } from "./uz";
export { en } from "./en";
export * from "./types";

/** Stored locale, or `uz` on a fresh profile / unavailable storage. */
export function readStoredLocale(): Locale {
  try {
    const stored = window.localStorage.getItem(LOCALE_STORAGE_KEY);
    return isLocale(stored) ? stored : DEFAULT_LOCALE;
  } catch {
    return DEFAULT_LOCALE;
  }
}

function storeLocale(locale: Locale): void {
  try {
    window.localStorage.setItem(LOCALE_STORAGE_KEY, locale);
  } catch {
    // Storage unavailable: the choice still applies for this session.
  }
}

// Without a provider (e.g. isolated component tests) the app default applies.
const I18nContext = createContext<I18n>(createI18n(DEFAULT_LOCALE));

export function I18nProvider({ children, initialLocale }: { children: ReactNode; initialLocale?: Locale }) {
  const [locale, setLocaleState] = useState<Locale>(() => initialLocale ?? readStoredLocale());

  const setLocale = useCallback((next: Locale) => {
    storeLocale(next);
    setLocaleState(next);
  }, []);

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  const value = useMemo(() => createI18n(locale, setLocale), [locale, setLocale]);
  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n(): I18n {
  return useContext(I18nContext);
}
