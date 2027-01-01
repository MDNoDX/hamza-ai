import { Button, Card } from "@hamza/ui";
import { useState } from "react";
import { errorCode, useCore } from "../core";
import { useI18n } from "../i18n";
import { ipc } from "../ipc";

/**
 * After HAMZA's data was removed and the app installed again, the Keychain still names the old
 * log and every approval is refused. Only the owner knows whether that is expected.
 */
export function AuditRestart() {
  const { t, errorMessage } = useI18n();
  const { state, reload } = useCore();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  if (state.kind !== "ready" || !state.audit.canRestart) return null;
  const restart = () => {
    setBusy(true);
    setError(null);
    ipc
      .auditRestart()
      .then(reload)
      .catch((e: unknown) => setError(errorCode(e)))
      .finally(() => setBusy(false));
  };
  return (
    <Card title={t("audit.restart.title")}>
      <p>{t("audit.restart.body")}</p>
      <p>{t("audit.restart.warning")}</p>
      <div className="setup__actions">
        <Button variant="primary" size="sm" disabled={busy} onClick={restart}>
          {t("audit.restart.action")}
        </Button>
      </div>
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
    </Card>
  );
}
