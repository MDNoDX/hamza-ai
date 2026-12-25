import { createElement, Fragment, type ReactNode } from "react";
import type { DependencyView } from "@hamza/ipc-types";
import { catalogForPlatform } from "../platform";
import { en } from "./en";
import { uzDate, uzTime } from "./uzDate";
import {
  DEFAULT_LOCALE,
  LOCALES,
  type Locale,
  type MessageKey,
  type Messages,
  type Params,
  type PluralKey,
} from "./types";
import { uz } from "./uz";

export const CATALOGS: Readonly<Record<Locale, Messages>> = {
  uz: catalogForPlatform(uz, "uz"),
  en: catalogForPlatform(en, "en"),
};

export function isLocale(value: unknown): value is Locale {
  return typeof value === "string" && (LOCALES as readonly string[]).includes(value);
}

/** Walks a dot-path through the nested catalog; null when it does not lead to a string. */
export function lookup(catalog: Messages, key: string): string | null {
  let node: unknown = catalog;
  for (const part of key.split(".")) {
    if (typeof node !== "object" || node === null || !Object.prototype.hasOwnProperty.call(node, part)) return null;
    node = (node as Record<string, unknown>)[part];
  }
  return typeof node === "string" ? node : null;
}

const PLACEHOLDER = /\{(\w+)\}/g;

export function interpolate(template: string, params?: Params): string {
  if (!params) return template;
  return template.replace(PLACEHOLDER, (whole, name: string) => {
    const value = params[name];
    return value === undefined ? whole : String(value);
  });
}

/** Placeholder names used by a message, e.g. `["count", "recent"]`. */
export function placeholders(template: string): string[] {
  return [...template.matchAll(PLACEHOLDER)].map((m) => m[1] ?? "").sort();
}

/**
 * Intl locale tag per UI locale. `uz` prefers `uz-Latn-UZ`, then `uz`; if the runtime has no
 * Uzbek data at all (older WebKit builds), it falls back to `en-US` so dates and numbers still
 * format sensibly — the text itself always comes from the catalog, never from Intl.
 */
export function resolveIntlLocale(locale: Locale): string {
  const candidates = locale === "uz" ? ["uz-Latn-UZ", "uz"] : ["en-US"];
  for (const tag of candidates) {
    if (
      Intl.DateTimeFormat.supportedLocalesOf(tag).length > 0 &&
      Intl.NumberFormat.supportedLocalesOf(tag).length > 0
    ) {
      return tag;
    }
  }
  return "en-US";
}

function pluralLocale(tag: string): string {
  return Intl.PluralRules.supportedLocalesOf(tag).length > 0 ? tag : "en-US";
}

const RELATIVE_UNITS: readonly [Intl.RelativeTimeFormatUnit, number][] = [
  ["day", 86_400],
  ["hour", 3_600],
  ["minute", 60],
  ["second", 1],
];

export interface I18n {
  locale: Locale;
  /** Locale tag actually used for Intl formatting (see `resolveIntlLocale`). */
  intlLocale: string;
  setLocale: (locale: Locale) => void;
  /** Typed message lookup with `{param}` interpolation. */
  t: (key: MessageKey, params?: Params) => string;
  /** Lookup for keys built at runtime (e.g. `capabilities.<id>.title`); null when absent. */
  tryT: (key: string, params?: Params) => string | null;
  /** Plural pair `x.one` / `x.other` chosen with `Intl.PluralRules`; `{count}` is filled in. */
  plural: (key: PluralKey, count: number, params?: Params) => string;
  /** Like `t` but placeholders may be React nodes (links, `<code>`). */
  rich: (key: MessageKey, params: Readonly<Record<string, ReactNode>>) => ReactNode;
  formatDate: (date: Date | number, options?: Intl.DateTimeFormatOptions) => string;
  formatTime: (date: Date | number, options?: Intl.DateTimeFormatOptions) => string;
  formatNumber: (value: number, options?: Intl.NumberFormatOptions) => string;
  formatRelative: (date: Date | number, now?: Date | number) => string;
  formatDependency: (dep: DependencyView) => string;
  /** Localized `errors.<code>`; unknown codes fall back to `errors.unknown`. */
  errorMessage: (code: string) => string;
  /** Localized capability title/description by registry id; falls back to the core's text. */
  capabilityTitle: (id: string, fallback: string) => string;
  capabilityDescription: (id: string, fallback: string) => string;
  /** Localized tool name (`tools.<name>`), else the capability title, else the raw name. */
  toolTitle: (tool: string, capability: string) => string;
  /** Localized reason for a blocked capability; falls back to the core's text. */
  blockedReason: (id: string, fallback: string) => string;
}

export function createI18n(locale: Locale, setLocale: (locale: Locale) => void = () => undefined): I18n {
  const catalog = CATALOGS[locale];
  const intlLocale = resolveIntlLocale(locale);
  // Chromium knows the tag but not Uzbek's separators; Russian writes numbers the same way.
  const numberLocale = locale === "uz" && !new Intl.NumberFormat(intlLocale).format(1.5).includes(",") ? "ru-RU" : intlLocale;
  const rules = new Intl.PluralRules(pluralLocale(intlLocale));

  const tryT = (key: string, params?: Params): string | null => {
    const template = lookup(catalog, key);
    return template === null ? null : interpolate(template, params);
  };
  const t = (key: MessageKey, params?: Params): string => tryT(key, params) ?? key;

  const plural = (key: PluralKey, count: number, params?: Params): string => {
    const all: Params = { count: formatNumberImpl(count), ...params };
    const category = rules.select(count);
    return tryT(`${key}.${category}`, all) ?? tryT(`${key}.other`, all) ?? key;
  };

  const formatNumberImpl = (value: number, options?: Intl.NumberFormatOptions): string =>
    new Intl.NumberFormat(numberLocale, options).format(value);

  const rich: I18n["rich"] = (key, params) => {
    const template = lookup(catalog, key) ?? key;
    const parts = template.split(/(\{\w+\})/);
    return createElement(
      Fragment,
      null,
      ...parts.map((part, i) => {
        const name = /^\{(\w+)\}$/.exec(part)?.[1];
        const value = name === undefined ? undefined : params[name];
        return createElement(Fragment, { key: i }, value === undefined ? part : value);
      }),
    );
  };

  const toDate = (d: Date | number) => (d instanceof Date ? d : new Date(d));

  return {
    locale,
    intlLocale,
    setLocale,
    t,
    tryT,
    plural,
    rich,
    formatDate: (date, options = { dateStyle: "medium", timeStyle: "short" }) =>
      locale === "uz" ? uzDate(toDate(date), options) : new Intl.DateTimeFormat(intlLocale, options).format(toDate(date)),
    formatTime: (date, options = { hour: "numeric", minute: "2-digit" }) =>
      locale === "uz" ? uzTime(toDate(date)) : new Intl.DateTimeFormat(intlLocale, options).format(toDate(date)),
    formatNumber: formatNumberImpl,
    formatRelative: (date, now = Date.now()) => {
      const seconds = Math.round((toDate(date).getTime() - toDate(now).getTime()) / 1000);
      const rtf = new Intl.RelativeTimeFormat(intlLocale, { numeric: "auto" });
      const abs = Math.abs(seconds);
      for (const [unit, size] of RELATIVE_UNITS) {
        if (abs >= size || unit === "second") return rtf.format(Math.trunc(seconds / size), unit);
      }
      return rtf.format(seconds, "second");
    },
    formatDependency: (dep) => {
      switch (dep.kind) {
        case "binary":
          return t("dependency.binary", { name: dep.name });
        case "api_key":
          // "cloud" = any cloud provider (chat.cloud), not a provider id.
          return dep.provider === "cloud" ? t("dependency.cloudKey") : t("dependency.api_key", { provider: dep.provider });
        case "worker":
          return t("dependency.worker", { name: dep.name });
        case "permission":
          return t("dependency.permission", { name: dep.name });
        case "model":
          // "local" = any installed local model (chat.local).
          return dep.id === "local" ? t("dependency.localModel") : t("dependency.model", { id: dep.id });
      }
    },
    errorMessage: (code) => tryT(`errors.${code}`) ?? t("errors.unknown"),
    capabilityTitle: (id, fallback) => tryT(`capabilities.${id}.title`) ?? fallback,
    toolTitle: (tool, capability) =>
      tryT(`tools.${tool}`) ?? tryT(`capabilities.${capability}.title`) ?? tool,
    capabilityDescription: (id, fallback) => tryT(`capabilities.${id}.description`) ?? fallback,
    blockedReason: (id, fallback) => tryT(`capabilities.${id}.reason`) ?? fallback,
  };
}

export { DEFAULT_LOCALE };
