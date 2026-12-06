import { Card, EmptyState, Skeleton, StatusBadge } from "@hamza/ui";
import { useCore } from "../core";
import { AuditList } from "../components/AuditList";
import { CapabilityPanel } from "../components/CapabilityPanel";
import { CoreNotice } from "../components/CoreNotice";

export function ActivityPage() {
  const { state } = useCore();
  const audit = state.kind === "ready" ? state.audit : null;
  return (
    <div className="stack">
      <p className="page__lead">Every action HAMZA records in its append-only, hash-chained audit log.</p>
      <Card
        title="Audit log"
        {...(audit
          ? {
              description: `${audit.records} ${audit.records === 1 ? "record" : "records"} in total · showing the ${audit.recent.length} most recent`,
              aside: (
                <StatusBadge
                  tone={audit.chain.state === "valid" ? "available" : "blocked"}
                  label={audit.chain.state === "valid" ? "Chain verified" : `Chain broken at #${audit.chain.at_seq}`}
                />
              ),
            }
          : {})}
        busy={state.kind === "loading"}
      >
        {state.kind === "loading" && (
          <>
            <span className="sr-only">Loading audit log…</span>
            <Skeleton lines={6} />
          </>
        )}
        <CoreNotice state={state} subject="the audit log" />
        {audit &&
          (audit.recent.length === 0 ? (
            <EmptyState title="No activity yet">
              <p>Actions HAMZA takes will be recorded here.</p>
            </EmptyState>
          ) : (
            <AuditList records={audit.recent} maxHeight={520} />
          ))}
      </Card>
      <CapabilityPanel ids={["core.audit"]} />
    </div>
  );
}
