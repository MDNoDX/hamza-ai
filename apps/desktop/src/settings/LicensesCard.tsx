import { Button, Card } from "@hamza/ui";
import { useState } from "react";
import { useI18n } from "../i18n";

/** The notices HAMZA must pass on (LICENSE_COMPLIANCE rule 5). Loaded only when opened. */
const loadNotices = () => import("../../../../THIRD_PARTY_NOTICES.txt?raw").then((m) => m.default);

export function LicensesCard() {
  const { t } = useI18n();
  const [text, setText] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  const toggle = () => {
    if (text !== null) {
      setText(null);
      return;
    }
    setFailed(false);
    loadNotices().then(setText, () => setFailed(true));
  };
  return (
    <Card title={t("settings.licenses.title")} description={t("settings.licenses.description")} className="settings__wide">
      <Button variant="ghost" aria-expanded={text !== null} onClick={toggle}>
        {t(text === null ? "settings.licenses.show" : "settings.licenses.hide")}
      </Button>
      {failed && <p role="alert">{t("settings.licenses.failed")}</p>}
      {text !== null && (
        <pre className="doc-text" lang="en" tabIndex={0} role="region" aria-label={t("settings.licenses.text")}>
          {text}
        </pre>
      )}
    </Card>
  );
}
