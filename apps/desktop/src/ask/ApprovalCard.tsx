import { Button, StatusBadge, type StatusTone } from "@hamza/ui";
import { useId } from "react";
import type { RiskLevelView } from "@hamza/ipc-types";
import { useI18n } from "../i18n";
import { riskLabel } from "../status";

/**
 * UI-side shape of an approval request. Phase 4 replaces this with the ts-rs type emitted by
 * hamza-policy; the card only renders what the core sends and returns the user's decision.
 */
export interface ApprovalRequest {
  id: string;
  capabilityTitle: string;
  capabilityId: string;
  risk: RiskLevelView;
  /** Plain-language summary of the action. */
  summary: string;
  /** Exact preview of what will happen (paths, commands, recipients). */
  preview: string;
  /** Whether the core says the action can be undone. */
  reversible: boolean;
}

const RISK_TONE: Record<RiskLevelView, StatusTone> = {
  READ_ONLY: "neutral",
  LOW: "planned",
  MODIFYING: "missing",
  HIGH_IMPACT: "blocked",
};

export interface ApprovalCardProps {
  request: ApprovalRequest;
  /** Without handlers the buttons are disabled: the card never decides on its own. */
  onApprove?: (id: string) => void;
  onDeny?: (id: string) => void;
}

export function ApprovalCard({ request, onApprove, onDeny }: ApprovalCardProps) {
  const i18n = useI18n();
  const { t } = i18n;
  const titleId = useId();
  return (
    <section className="approval" data-risk={request.risk} aria-labelledby={titleId} role="group">
      <header className="approval__head">
        <div>
          <p className="eyebrow">{t("approval.needed")}</p>
          <h3 id={titleId} className="approval__title">
            {i18n.capabilityTitle(request.capabilityId, request.capabilityTitle)}
          </h3>
        </div>
        <StatusBadge tone={RISK_TONE[request.risk]} label={riskLabel(request.risk, i18n)} />
      </header>
      <p className="approval__summary">{request.summary}</p>
      <pre className="approval__preview" aria-label={t("approval.previewLabel")}>
        {request.preview}
      </pre>
      <p className="approval__meta">
        <code>{request.capabilityId}</code> · {request.reversible ? t("approval.reversible") : t("approval.irreversible")}
      </p>
      <div className="approval__actions">
        <Button variant="ghost" size="sm" disabled={!onDeny} onClick={() => onDeny?.(request.id)}>
          {t("approval.deny")}
        </Button>
        <Button variant="primary" size="sm" disabled={!onApprove} onClick={() => onApprove?.(request.id)}>
          {t("approval.approveOnce")}
        </Button>
      </div>
    </section>
  );
}
