import { Button, Card, StatusBadge, type StatusTone } from "@hamza/ui";
import { useCallback, useEffect, useState } from "react";
import type { AccessView, PermissionsView, PrivacyPaneView } from "@hamza/ipc-types";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { IS_WINDOWS } from "../platform";

const TONE: Record<AccessView, StatusTone> = { granted: "available", not_granted: "missing", unknown: "neutral" };

/** Rows in display order; panes without a prompt-free check show no status. */
const ROWS: readonly { pane: PrivacyPaneView; key: keyof PermissionsView | null }[] = [
  { pane: "microphone", key: "microphone" },
  { pane: "full_disk_access", key: "fullDiskAccess" },
  { pane: "files_and_folders", key: null },
  { pane: "screen_recording", key: "screenRecording" },
  { pane: "accessibility", key: null },
];
/** Windows asks desktop apps for the microphone only. */
const SHOWN = IS_WINDOWS ? ROWS.filter((r) => r.pane === "microphone") : ROWS;

/** macOS privacy permissions: status where macOS allows a silent check, and a link to change. */
export function PermissionsCard() {
  const { t, errorMessage } = useI18n();
  const [view, setView] = useState<PermissionsView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const load = useCallback(() => {
    if (!isTauri()) return;
    void ipc
      .permissionsStatus()
      .then(setView)
      .catch((e: unknown) => setError(errorCode(e)));
  }, []);
  useEffect(load, [load]);
  if (!view && !error) return null;
  const open = (pane: PrivacyPaneView) => {
    setError(null);
    void ipc.permissionsOpen(pane).catch((e: unknown) => setError(errorCode(e)));
  };
  return (
    <Card title={t("permissions.title")} description={t("permissions.description")}>
      {view && (
        <ul className="providers" aria-label={t("permissions.title")}>
          {SHOWN.map(({ pane, key }) => {
            const state = key ? view[key] : null;
            return (
              <li key={pane} className="provider">
                <div className="provider__head">
                  <div>
                    <p className="provider__name">{t(`permissions.items.${pane}.title`)}</p>
                    <p className="provider__meta">{t(`permissions.items.${pane}.hint`)}</p>
                  </div>
                  <div className="provider__row">
                    {state && <StatusBadge tone={TONE[state]} label={t(`permissions.state.${state}`)} />}
                    <Button variant="ghost" size="sm" onClick={() => open(pane)}>
                      {t("permissions.open")}
                    </Button>
                  </div>
                </div>
              </li>
            );
          })}
        </ul>
      )}
      <Button variant="ghost" size="sm" onClick={load}>
        {t("permissions.refresh")}
      </Button>
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
    </Card>
  );
}
