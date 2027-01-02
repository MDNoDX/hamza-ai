import { Button } from "@hamza/ui";
import { useId, useState } from "react";
import { useCopy } from "../components/CopyText";
import { useI18n } from "../i18n";
import { uzDay } from "../i18n/uzDate";
import { missingFields, PETITION_FIELDS, petitionText, type PetitionValues } from "./petition";

/** Fills a fixed Uzbek request. Works without a model; nothing is sent or saved. */
export function PetitionForm({ id }: { id: string }) {
  const { t } = useI18n();
  const field = useId();
  const [values, setValues] = useState<PetitionValues>(() => ({
    to: "", role: "", name: "", request: "", reason: "", date: uzDay(new Date()),
  }));
  const text = petitionText(values);
  const missing = missingFields(values);
  const { copied, copy } = useCopy(text);
  return (
    <section id={id} className="petition" aria-label={t("ask.petition.open")}>
      <p className="muted">{t("ask.petition.lead")}</p>
      <form className="skill-form petition__fields" onSubmit={(e) => e.preventDefault()}>
        {PETITION_FIELDS.map((f) => (
          <div key={f} className="skill-form__row">
            <label htmlFor={`${field}-${f}`}>{t(`ask.petition.${f}.label`)}</label>
            <input
              id={`${field}-${f}`}
              type="text"
              maxLength={500}
              autoComplete="off"
              aria-describedby={`${field}-${f}-hint`}
              value={values[f]}
              onChange={(e) => setValues({ ...values, [f]: e.target.value })}
            />
            <small id={`${field}-${f}-hint`} className="muted">
              {t(`ask.petition.${f}.hint`)}
            </small>
          </div>
        ))}
      </form>
      <h3 id={`${field}-preview`} className="setup__title">
        {t("ask.petition.preview")}
      </h3>
      <pre className="petition__text" lang="uz" aria-labelledby={`${field}-preview`} role="group">
        {text}
      </pre>
      {missing.length > 0 && (
        <p className="muted">
          {t("ask.petition.missing", { fields: missing.map((f) => t(`ask.petition.${f}.label`)).join(", ") })}
        </p>
      )}
      <div>
        <Button variant="primary" size="sm" onClick={copy}>
          {copied ? t("messages.copied") : t("messages.copy")}
        </Button>
        <span className="sr-only" role="status">
          {copied ? t("messages.copied") : ""}
        </span>
      </div>
    </section>
  );
}
