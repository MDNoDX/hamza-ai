import { Button, Card, EmptyState, Skeleton } from "@hamza/ui";
import { useCallback, useEffect, useState } from "react";
import type { TaskView, UsageRowView } from "@hamza/ipc-types";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { formatUsd } from "./ProvidersCard";

type Load<T> = { kind: "loading" } | { kind: "unavailable" } | { kind: "error"; code: string } | { kind: "ready"; rows: T[] };

function useRecent<T>(fetch: () => Promise<T[]>): [Load<T>, () => void] {
  const [load, setLoad] = useState<Load<T>>({ kind: "loading" });
  const refresh = useCallback(() => {
    if (!isTauri()) {
      setLoad({ kind: "unavailable" });
      return;
    }
    setLoad({ kind: "loading" });
    void fetch()
      .then((rows) => setLoad({ kind: "ready", rows }))
      .catch((e: unknown) => setLoad({ kind: "error", code: errorCode(e) }));
  }, [fetch]);
  useEffect(refresh, [refresh]);
  return [load, refresh];
}

const fetchUsage = () => ipc.usageRecent(25);
const fetchTasks = () => ipc.tasksRecent(20);

function Status<T>({ load, emptyTitle, emptyBody }: { load: Load<T>; emptyTitle: string; emptyBody: string }) {
  const { t, errorMessage } = useI18n();
  if (load.kind === "loading") return <Skeleton lines={4} />;
  if (load.kind === "unavailable")
    return (
      <EmptyState title={t("providers.unavailableTitle")}>
        <p>{t("providers.unavailableBody")}</p>
      </EmptyState>
    );
  if (load.kind === "error")
    return (
      <p className="provider__result" role="alert">
        {errorMessage(load.code)}
      </p>
    );
  if (load.rows.length === 0)
    return (
      <EmptyState title={emptyTitle}>
        <p>{emptyBody}</p>
      </EmptyState>
    );
  return null;
}

/** The usage ledger: one row per model request, failed and cancelled ones included. */
export function UsageCard() {
  const i18n = useI18n();
  const { t } = i18n;
  const [load, refresh] = useRecent<UsageRowView>(fetchUsage);
  const tokens = (n: number | null) => (n === null ? "—" : i18n.formatNumber(n));
  return (
    <Card
      title={t("usage.title")}
      description={t("usage.description")}
      busy={load.kind === "loading"}
      className="settings__wide"
      aside={
        <Button variant="ghost" size="sm" onClick={refresh}>
          {t("core.refresh")}
        </Button>
      }
    >
      <Status load={load} emptyTitle={t("usage.emptyTitle")} emptyBody={t("usage.emptyBody")} />
      {load.kind === "ready" && load.rows.length > 0 && (
        <div className="usage-scroll">
          <table className="usage-table" aria-label={t("usage.title")}>
            <thead>
              <tr>
                <th>{t("usage.col.time")}</th>
                <th>{t("usage.col.model")}</th>
                <th className="num">{t("usage.col.input")}</th>
                <th className="num">{t("usage.col.output")}</th>
                <th className="num">{t("usage.col.cost")}</th>
                <th className="num">{t("usage.col.duration")}</th>
                <th>{t("usage.col.outcome")}</th>
              </tr>
            </thead>
            <tbody>
              {load.rows.map((r) => (
                <tr key={r.id}>
                  <td>{i18n.formatTime(r.ts * 1000)}</td>
                  <td>
                    {r.provider} · {r.model}
                    {r.fallbackCount > 0 && <> · {t("usage.fallback", { n: r.fallbackCount })}</>}
                  </td>
                  <td className="num">{tokens(r.inputTokens)}</td>
                  <td className="num">{tokens(r.outputTokens)}</td>
                  <td className="num">{r.costUsdMicros === null ? t("usage.unknownCost") : formatUsd(r.costUsdMicros, i18n)}</td>
                  <td className="num">{t("usage.seconds", { s: i18n.formatNumber(r.durationMs / 1000, { maximumFractionDigits: 1 }) })}</td>
                  <td>{r.errorCode ? i18n.errorMessage(r.errorCode) : t(`usage.outcome.${r.outcome === "ok" ? "ok" : r.outcome === "cancelled" ? "cancelled" : "error"}`)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Card>
  );
}

/** Recent tasks (chat runs and plans) with their steps, from the task store. */
export function TasksCard() {
  const i18n = useI18n();
  const { t } = i18n;
  const [load, refresh] = useRecent<TaskView>(fetchTasks);
  return (
    <Card
      title={t("tasksView.title")}
      description={t("tasksView.description")}
      busy={load.kind === "loading"}
      aside={
        <Button variant="ghost" size="sm" onClick={refresh}>
          {t("core.refresh")}
        </Button>
      }
    >
      <Status load={load} emptyTitle={t("tasksView.emptyTitle")} emptyBody={t("tasksView.emptyBody")} />
      {load.kind === "ready" && load.rows.length > 0 && (
        <ul className="task-list" aria-label={t("tasksView.title")}>
          {load.rows.map((task) => (
            <li key={task.id} className="task-list__item">
              <div className="task-list__head">
                <p className="task-list__title">{task.title}</p>
                <span className="task-list__meta">{i18n.tryT(`tasksView.status.${task.status}`) ?? task.status}</span>
              </div>
              <p className="task-list__meta">
                {i18n.tryT(`tasksView.kind.${task.kind}`) ?? task.kind} · {i18n.formatDate(task.createdAt * 1000)}
                {task.errorCode && <> · {i18n.errorMessage(task.errorCode)}</>}
              </p>
              {task.steps.length > 0 && (
                <ol className="plan__steps">
                  {task.steps.map((s) => (
                    <li key={s.idx} className="plan__step">
                      <span className="plan__step-title">{s.title}</span>
                      <span className="plan__step-tool">{i18n.tryT(`ask.stepState.${s.status}`) ?? s.status}</span>
                    </li>
                  ))}
                </ol>
              )}
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}
