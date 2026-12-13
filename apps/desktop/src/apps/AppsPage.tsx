import { Button, Card } from "@hamza/ui";
import { useCallback, useEffect, useState } from "react";
import type { ProcessesView, RunningAppView } from "@hamza/ipc-types";
import { CapabilityPanel } from "../components/CapabilityPanel";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { DESTINATIONS } from "../navigation";

/** Running apps and busy processes; an app can be asked to quit after a confirm click. */
export function AppsPage() {
  const { t, errorMessage, formatNumber } = useI18n();
  const [view, setView] = useState<ProcessesView | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const load = useCallback(() => {
    if (!isTauri()) return;
    setLoading(true);
    setError(null);
    void ipc
      .processesList()
      .then(setView)
      .catch((e: unknown) => setError(errorCode(e)))
      .finally(() => setLoading(false));
  }, []);
  useEffect(load, [load]);

  const quit = (a: RunningAppView) => {
    if (!a.bundleId) return;
    setError(null);
    setNotice(null);
    void ipc
      .appQuit(a.pid, a.bundleId)
      .then((ok) => {
        setNotice(t(ok ? "appsView.asked" : "appsView.refused", { name: a.name }));
        // Give the app a moment to close before re-reading.
        window.setTimeout(load, 1500);
      })
      .catch((e: unknown) => setError(errorCode(e)));
  };

  const mb = (bytes: number) => formatNumber(Math.round(bytes / 1e6));
  const cpu = (v: number) => formatNumber(v, { maximumFractionDigits: 1 });

  return (
    <div className="stack">
      <p className="page__lead">{t("destinations.apps.summary")}</p>
      {isTauri() && (
        <div className="provider__row">
          <Button variant="ghost" onClick={load} disabled={loading}>
            {t("appsView.refresh")}
          </Button>
          {loading && (
            <span className="provider__meta" role="status">
              {t("appsView.loading")}
            </span>
          )}
        </div>
      )}
      {notice && (
        <p className="provider__result" role="status">
          {notice}
        </p>
      )}
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
      {view && (
        <>
          <Card title={t("appsView.appsTitle")} description={t("appsView.appsDescription")}>
            {view.apps.length === 0 ? (
              <p className="provider__meta">{t("appsView.empty")}</p>
            ) : (
              <ul className="providers" aria-label={t("appsView.appsTitle")}>
                {view.apps.map((a) => (
                  <AppRow key={a.pid} app={a} mb={mb} cpu={cpu} onQuit={quit} />
                ))}
              </ul>
            )}
          </Card>
          <Card
            title={t("appsView.processesTitle")}
            description={t("appsView.processesDescription", { count: view.totalProcesses })}
          >
            <ul className="providers" aria-label={t("appsView.processesTitle")}>
              {view.processes.map((p) => (
                <li key={p.pid} className="provider">
                  <div className="provider__head">
                    <div>
                      <p className="provider__name">{p.name}</p>
                      <p className="provider__meta">
                        {t("appsView.cpu", { value: cpu(p.cpuPercent) })}
                        {" · "}
                        {t("appsView.memory", { value: mb(p.memoryBytes) })}
                        {!p.mine && ` · ${t("appsView.system")}`}
                      </p>
                    </div>
                  </div>
                </li>
              ))}
            </ul>
          </Card>
        </>
      )}
      <CapabilityPanel ids={DESTINATIONS.apps.capabilities} />
    </div>
  );
}

function AppRow({
  app,
  mb,
  cpu,
  onQuit,
}: {
  app: RunningAppView;
  mb: (b: number) => string;
  cpu: (v: number) => string;
  onQuit: (a: RunningAppView) => void;
}) {
  const { t } = useI18n();
  const [confirming, setConfirming] = useState(false);
  return (
    <li className="provider">
      <div className="provider__head">
        <div>
          <p className="provider__name">{app.name}</p>
          <p className="provider__meta">
            {app.cpuPercent !== null && t("appsView.cpu", { value: cpu(app.cpuPercent) })}
            {app.memoryBytes !== null && ` · ${t("appsView.memory", { value: mb(app.memoryBytes) })}`}
            {app.active && ` · ${t("appsView.active")}`}
            {app.hidden && ` · ${t("appsView.hidden")}`}
          </p>
        </div>
        {app.canQuit && (
          <div className="provider__row">
            {confirming ? (
              <>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => {
                    setConfirming(false);
                    onQuit(app);
                  }}
                >
                  {t("appsView.confirm")}
                </Button>
                <Button variant="ghost" size="sm" onClick={() => setConfirming(false)}>
                  {t("appsView.cancel")}
                </Button>
              </>
            ) : (
              <Button variant="ghost" size="sm" onClick={() => setConfirming(true)}>
                {t("appsView.quit")}
              </Button>
            )}
          </div>
        )}
      </div>
    </li>
  );
}
