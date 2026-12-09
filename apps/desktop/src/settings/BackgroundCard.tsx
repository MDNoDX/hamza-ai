import { Card } from "@hamza/ui";
import { useEffect, useId, useState } from "react";
import type { ShellView } from "@hamza/ipc-types";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";

/** Background mode: menu bar after the window closes, and start at login. */
export function BackgroundCard() {
  const { t, errorMessage } = useI18n();
  const bgId = useId();
  const loginId = useId();
  const [view, setView] = useState<ShellView | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (!isTauri()) return;
    void ipc
      .shellOptions()
      .then(setView)
      .catch((e: unknown) => setError(errorCode(e)));
  }, []);
  const apply = (p: Promise<ShellView>) => {
    setError(null);
    void p.then(setView).catch((e: unknown) => setError(errorCode(e)));
  };
  if (!view && !error) return null;
  return (
    <Card title={t("shell.title")} description={t("shell.description")}>
      {view && (
        <div className="memory__options">
          <label htmlFor={bgId} className="providers__toggle">
            <input
              id={bgId}
              type="checkbox"
              checked={view.background}
              onChange={(e) => apply(ipc.shellSetBackground(e.target.checked))}
            />
            {t("shell.background")}
          </label>
          <p className="provider__meta">{t("shell.backgroundHint")}</p>
          <label htmlFor={loginId} className="providers__toggle">
            <input
              id={loginId}
              type="checkbox"
              checked={view.launchAtLogin}
              onChange={(e) => apply(ipc.shellSetLaunchAtLogin(e.target.checked))}
            />
            {t("shell.login")}
          </label>
          <p className="provider__meta">{t("shell.loginHint")}</p>
        </div>
      )}
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
    </Card>
  );
}
