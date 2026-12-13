import { Button, Card } from "@hamza/ui";
import { useCallback, useEffect, useId, useMemo, useState } from "react";
import type { InstalledAppView, ProcessesView, RunningAppView } from "@hamza/ipc-types";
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
      {isTauri() && <InstalledApps />}
      <CapabilityPanel ids={DESTINATIONS.apps.capabilities} />
    </div>
  );
}

/** Rows shown before the owner narrows the search. */
const SHOWN = 20;

function InstalledApps() {
  const { t, errorMessage } = useI18n();
  const searchId = useId();
  const [apps, setApps] = useState<InstalledAppView[] | null>(null);
  const [query, setQuery] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [opened, setOpened] = useState<string | null>(null);
  useEffect(() => {
    void ipc
      .appsInstalled()
      .then(setApps)
      .catch((e: unknown) => setError(errorCode(e)));
  }, []);
  const matching = useMemo(() => {
    const q = query.trim().toLowerCase();
    return (apps ?? []).filter((a) => !q || a.name.toLowerCase().includes(q) || a.bundleId.toLowerCase().includes(q));
  }, [apps, query]);
  const open = (a: InstalledAppView) => {
    setError(null);
    setOpened(null);
    void ipc
      .appOpen(a.bundleId)
      .then(() => setOpened(a.name))
      .catch((e: unknown) => setError(errorCode(e)));
  };
  if (!apps && !error) return null;
  return (
    <Card title={t("appsView.installedTitle")} description={t("appsView.installedDescription", { count: apps?.length ?? 0 })}>
      <div className="provider__row">
        <label className="sr-only" htmlFor={searchId}>
          {t("appsView.search")}
        </label>
        <input
          id={searchId}
          type="search"
          className="memory__input"
          placeholder={t("appsView.search")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </div>
      {opened && (
        <p className="provider__result" role="status">
          {t("appsView.opened", { name: opened })}
        </p>
      )}
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
      <ul className="providers" aria-label={t("appsView.installedTitle")}>
        {matching.slice(0, SHOWN).map((a) => (
          <li key={a.bundleId} className="provider">
            <div className="provider__head">
              <div>
                <p className="provider__name">{a.name}</p>
                <p className="provider__meta">
                  {a.bundleId}
                  {a.version && ` · ${a.version}`}
                </p>
              </div>
              <div className="provider__row">
                <Button variant="ghost" size="sm" onClick={() => open(a)}>
                  {t("appsView.open")}
                </Button>
              </div>
            </div>
          </li>
        ))}
      </ul>
      {matching.length > SHOWN && <p className="provider__meta">{t("appsView.more", { count: matching.length - SHOWN })}</p>}
    </Card>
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
