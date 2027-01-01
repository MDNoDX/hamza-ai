import { Card, EmptyState, Skeleton, StatusBadge } from "@hamza/ui";
import { useCore } from "../core";
import { ActivityHistory } from "../components/ActivityHistory";
import { AuditRestart } from "../components/AuditRestart";
import { AuditList } from "../components/AuditList";
import { CapabilityPanel } from "../components/CapabilityPanel";
import { CoreNotice } from "../components/CoreNotice";
import { useI18n } from "../i18n";
import { isTauri } from "../ipc";
import { presentChain } from "../status";
import { TasksCard } from "../settings/UsageCard";

export function ActivityPage() {
  const { state } = useCore();
  const i18n = useI18n();
  const { t, plural } = i18n;
  const audit = state.kind === "ready" ? state.audit : null;
  return (
    <div className="stack">
      <p className="page__lead">{t("activity.lead")}</p>
      <AuditRestart />
      <Card
        title={t("activity.title")}
        {...(audit
          ? {
              description: plural("activity.summary", audit.records, { recent: audit.recent.length }),
              aside: <StatusBadge {...presentChain(audit.chain, i18n)} />,
            }
          : {})}
        busy={state.kind === "loading"}
      >
        {state.kind === "loading" && (
          <>
            <span className="sr-only">{t("activity.loading")}</span>
            <Skeleton lines={6} />
          </>
        )}
        <CoreNotice state={state} subject="auditLog" />
        {audit && isTauri() && audit.recent.length > 0 && <ActivityHistory />}
        {audit &&
          !isTauri() &&
          (audit.recent.length === 0 ? (
            <EmptyState title={t("activity.emptyTitle")}>
              <p>{t("activity.emptyBody")}</p>
            </EmptyState>
          ) : (
            <AuditList records={audit.recent} maxHeight={520} />
          ))}
        {audit && isTauri() && audit.recent.length === 0 && (
          <EmptyState title={t("activity.emptyTitle")}>
            <p>{t("activity.emptyBody")}</p>
          </EmptyState>
        )}
      </Card>
      <TasksCard />
      <CapabilityPanel ids={["core.audit"]} />
    </div>
  );
}
