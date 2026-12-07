import type { uz } from "./uz";

/** The catalog shape; `uz.ts` is the source of truth and `en.ts` is typed to it. */
export type Messages = typeof uz;

export type Locale = "uz" | "en";
export const LOCALES: readonly Locale[] = ["uz", "en"];
export const DEFAULT_LOCALE: Locale = "uz";
export const LOCALE_STORAGE_KEY = "hamza.locale";

type Join<P extends string, K extends string> = P extends "" ? K : `${P}.${K}`;

/** Every dot-path that leads to a string in the catalog. */
export type Paths<T, P extends string = ""> = {
  [K in keyof T & string]: T[K] extends string ? Join<P, K> : Paths<T[K], Join<P, K>>;
}[keyof T & string];

export type MessageKey = Paths<Messages>;

/** Base keys of plural pairs: `x` for `x.one` + `x.other`. */
export type PluralKey = MessageKey extends infer K ? (K extends `${infer B}.other` ? B : never) : never;

export type Params = Readonly<Record<string, string | number>>;

/** Error codes the core can send (`IpcError.code`); each has an `errors.<code>` message. */
export type ErrorCode = keyof Messages["errors"];
