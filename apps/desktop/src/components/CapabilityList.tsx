import { StatusBadge, VirtualList } from "@hamza/ui";
import type { CapabilityView } from "../ipc";
import { NETWORK_LABEL, RISK_LABEL, presentStatus } from "../status";

export function CapabilityRow({ cap }: { cap: CapabilityView }) {
  const s = presentStatus(cap.status);
  return (
    <div className="cap-row" data-status={cap.status.status}>
      <div className="cap-row__text">
        <p className="cap-row__title">
          {cap.title} <code className="cap-row__id">{cap.id}</code>
        </p>
        <p className="cap-row__desc">{cap.description}</p>
        <p className="cap-row__meta">
          <span>{RISK_LABEL[cap.risk] ?? cap.risk}</span>
          <span aria-hidden="true">·</span>
          <span>{NETWORK_LABEL[cap.network] ?? cap.network}</span>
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
