import { Button, Card, Skeleton } from "@hamza/ui";
import { useCallback, useEffect, useId, useState, type FormEvent } from "react";
import type { WebSearchStatusView } from "@hamza/ipc-types";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";

/** The owner's Brave Search key (stored only in the Keychain) and this month's searches. */
export function SearchKeyCard({ onChange }: { onChange?: (s: WebSearchStatusView) => void }) {
  const { t, errorMessage, formatNumber } = useI18n();
  const id = useId();
  const [status, setStatus] = useState<WebSearchStatusView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [editing, setEditing] = useState(false);
  const [key, setKey] = useState("");

  const apply = useCallback(
    (p: Promise<WebSearchStatusView>) => {
      setError(null);
      void p
        .then((s) => {
          setStatus(s);
          onChange?.(s);
        })
        .catch((e: unknown) => setError(errorCode(e)));
    },
    [onChange],
  );

  useEffect(() => {
    if (isTauri()) apply(ipc.webSearchStatus());
  }, [apply]);

  if (!isTauri()) return null;

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!key.trim()) return;
    apply(ipc.webSearchSetKey(key));
    // Never keep the key in the UI once it is handed to the core.
    setKey("");
    setEditing(false);
  };

  return (
    <Card title={t("searchKey.title")} description={t("searchKey.description")}>
      {!status && !error && <Skeleton lines={2} />}
      {status && (
        <p className="provider__meta">
          {t("searchKey.usage", { used: formatNumber(status.used), limit: formatNumber(status.limit) })}
        </p>
      )}
      {status?.keySaved && !editing ? (
        <div className="provider__row">
          <span className="provider__meta">{t("providers.keyStored")}</span>
          <Button variant="ghost" size="sm" onClick={() => setEditing(true)}>
            {t("providers.replaceKey")}
          </Button>
          <Button variant="ghost" size="sm" onClick={() => apply(ipc.webSearchRemoveKey())}>
            {t("providers.removeKey")}
          </Button>
        </div>
      ) : (
        status && (
          <form className="provider__row" onSubmit={submit}>
            <label className="sr-only" htmlFor={id}>
              {t("searchKey.keyLabel")}
            </label>
            <input
              id={id}
              type="password"
              autoComplete="off"
              spellCheck={false}
              placeholder={t("providers.keyPlaceholder")}
              value={key}
              onChange={(e) => setKey(e.target.value)}
            />
            <Button type="submit" variant="primary" size="sm" disabled={!key.trim()}>
              {t("providers.saveKey")}
            </Button>
            {editing && (
              <Button variant="ghost" size="sm" onClick={() => setEditing(false)}>
                {t("providers.cancel")}
              </Button>
            )}
          </form>
        )
      )}
      {status && !status.keySaved && (
        <>
          <p className="provider__meta">{t("searchKey.howTo")}</p>
          <div className="provider__row">
            <Button
              variant="secondary"
              size="sm"
              onClick={() => void ipc.webSearchOpenKeyPage().catch((e: unknown) => setError(errorCode(e)))}
            >
              {t("searchKey.getKey")}
            </Button>
          </div>
        </>
      )}
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
    </Card>
  );
}
