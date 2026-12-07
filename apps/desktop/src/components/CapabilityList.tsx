import { StatusBadge, VirtualList } from "@hamza/ui";
import type { CapabilityView } from "../ipc";
import { useI18n } from "../i18n";
import { networkLabel, presentStatus, riskLabel } from "../status";

export function CapabilityRow({ cap }: { cap: CapabilityView }) {
  const i18n = useI18n();
  const s = presentStatus(cap.status, cap, i18n);
  return (
    <div className="cap-row" data-status={cap.status.status}>
      <div className="cap-row__text">
        <p className="cap-row__title">
          {i18n.capabilityTitle(cap.id, cap.title)} <code className="cap-row__id">{cap.id}</code>
        </p>
        <p className="cap-row__desc">{i18n.capabilityDescription(cap.id, cap.description)}</p>
        <p className="cap-row__meta">
          <span>{riskLabel(cap.risk, i18n)}</span>
          <span aria-hidden="true">·</span>
          <span>{networkLabel(cap.network, i18n)}</span>
          {s.detail && (
            <>
              <span aria-hidden="true">·</span>
              <span className="cap-row__detail">{s.detail}</span>
            </>
          )}
        </p>
      </div>
      <StatusBadge tone={s.tone} label={s.label} />
    </div>
  );
}

/** Virtualized registry list. Status text comes from presentStatus(), never from the caller. */
export function CapabilityList({
  capabilities,
  label,
  className,
}: {
  capabilities: readonly CapabilityView[];
  label: string;
  className?: string;
}) {
  return (
    <VirtualList
      items={capabilities}
      label={label}
      estimateSize={76}
      getKey={(c) => c.id}
      renderItem={(c) => <CapabilityRow cap={c} />}
      className={["cap-list", className].filter(Boolean).join(" ")}
    />
  );
}
