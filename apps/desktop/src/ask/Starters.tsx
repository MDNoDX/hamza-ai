import { Button } from "@hamza/ui";
import { useI18n } from "../i18n";
import type { ComposerInsert } from "./Composer";

const IDS = ["plan", "letter", "translate", "explain"] as const;

/** Examples that fill the field. The owner completes and sends them; nothing is sent from here. */
export function Starters({ onPick }: { onPick: (insert: Omit<ComposerInsert, "seq">) => void }) {
  const { t } = useI18n();
  const texts = IDS.map((id) => t(`ask.starters.${id}.text`));
  return (
    <ul className="starters" aria-label={t("ask.startersLabel")}>
      {IDS.map((id, i) => (
        <li key={id}>
          <Button size="sm" onClick={() => onPick({ text: texts[i] ?? "", replaces: texts, focus: true })}>
            {t(`ask.starters.${id}.label`)}
          </Button>
        </li>
      ))}
    </ul>
  );
}
