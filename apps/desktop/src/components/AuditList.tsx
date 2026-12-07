import { VirtualList } from "@hamza/ui";
import { useI18n } from "../i18n";
import type { AuditSummary } from "../ipc";

type AuditRecord = AuditSummary["recent"][number];

export function AuditRow({ record }: { record: AuditRecord }) {
  const { t, formatDate } = useI18n();
  const date = new Date(record.ts * 1000);
  return (
    <div className="audit-row">
      <span className="audit-row__seq">#{record.seq}</span>
      <div className="audit-row__text">
        <p className="audit-row__main">
          <code className="audit-row__cap">{record.capability}</code>
          <span className="audit-row__outcome" data-raw>{record.outcome}</span>
        </p>
        <p className="audit-row__meta">
          <time dateTime={date.toISOString()}>{formatDate(date)}</time>
          <span aria-hidden="true">·</span>
          <span>{t("audit.decision", { decision: record.decision })}</span>
        </p>
      </div>
    </div>
  );
}

/** Virtualized audit records, newest first as delivered by the core. */
export function AuditList({ records, maxHeight }: { records: readonly AuditRecord[]; maxHeight: number }) {
  const { t } = useI18n();
  return (
    <VirtualList
      items={records}
      label={t("audit.listLabel")}
      estimateSize={58}
      maxHeight={maxHeight}
      getKey={(r) => r.seq}
      renderItem={(r) => <AuditRow record={r} />}
      className="audit-list"
    />
  );
}
