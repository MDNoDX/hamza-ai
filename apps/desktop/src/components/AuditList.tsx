import { VirtualList } from "@hamza/ui";
import type { AuditSummary } from "../ipc";

type AuditRecord = AuditSummary["recent"][number];

const timeFormat = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

export function AuditRow({ record }: { record: AuditRecord }) {
  const date = new Date(record.ts * 1000);
  return (
    <div className="audit-row">
      <span className="audit-row__seq">#{record.seq}</span>
      <div className="audit-row__text">
        <p className="audit-row__main">
          <code className="audit-row__cap">{record.capability}</code>
          <span className="audit-row__outcome">{record.outcome}</span>
        </p>
        <p className="audit-row__meta">
          <time dateTime={date.toISOString()}>{timeFormat.format(date)}</time>
          <span aria-hidden="true">·</span>
          <span>decision: {record.decision}</span>
        </p>
      </div>
    </div>
  );
}

/** Virtualized audit records, newest first as delivered by the core. */
export function AuditList({ records, maxHeight }: { records: readonly AuditRecord[]; maxHeight: number }) {
  return (
    <VirtualList
      items={records}
      label="Audit records"
      estimateSize={58}
      maxHeight={maxHeight}
      getKey={(r) => r.seq}
      renderItem={(r) => <AuditRow record={r} />}
      className="audit-list"
    />
  );
}
