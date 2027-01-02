import { useId } from "react";
import { LOCALES, useI18n } from "../i18n";

/** Interface language. `compact`: one row, for the first-run screen. */
export function LanguageChoice({ compact = false }: { compact?: boolean }) {
  const { t, locale, setLocale } = useI18n();
  const name = useId();
  return (
    <fieldset className={compact ? "radio-group radio-group--row" : "radio-group"}>
      <legend className="sr-only">{t("language.legend")}</legend>
      {LOCALES.map((value) => (
        <label key={value} className="radio">
          <input type="radio" name={name} value={value} checked={locale === value} onChange={() => setLocale(value)} />
          <span className="radio__label">{t(`language.${value}`)}</span>
        </label>
      ))}
    </fieldset>
  );
}
