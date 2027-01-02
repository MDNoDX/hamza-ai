import { Button } from "@hamza/ui";
import { useId, useState } from "react";
import { useI18n } from "../i18n";
import type { ComposerInsert } from "./Composer";
import { PetitionForm } from "./PetitionForm";

const IDS = ["plan", "letter", "translate", "explain"] as const;

/**
 * Examples that fill the field: the owner completes and sends them, nothing is sent from here.
 * The last one opens a form that needs no model, so it is also there (alone) while none is connected.
 */
export function Starters({ onPick }: { onPick?: (insert: Omit<ComposerInsert, "seq">) => void }) {
  const { t } = useI18n();
  const formId = useId();
  const [form, setForm] = useState(false);
  const texts = IDS.map((id) => t(`ask.starters.${id}.text`));
  return (
    <>
      {!onPick && <p className="muted starters__alone">{t("ask.petition.withoutModel")}</p>}
      <ul className="starters" aria-label={t("ask.startersLabel")}>
        {onPick &&
          IDS.map((id, i) => (
            <li key={id}>
              <Button size="sm" onClick={() => onPick({ text: texts[i] ?? "", replaces: texts, focus: true })}>
                {t(`ask.starters.${id}.label`)}
              </Button>
            </li>
          ))}
        <li>
          <Button size="sm" aria-expanded={form} aria-controls={form ? formId : undefined} onClick={() => setForm(!form)}>
            {t("ask.petition.open")}
          </Button>
        </li>
      </ul>
      {form && <PetitionForm id={formId} />}
    </>
  );
}
