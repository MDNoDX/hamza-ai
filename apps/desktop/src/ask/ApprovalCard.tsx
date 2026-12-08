import { Button, StatusBadge, type StatusTone } from "@hamza/ui";
import { useId, useState } from "react";
import type { RiskLevelView } from "@hamza/ipc-types";
import { useI18n } from "../i18n";
import { riskLabel } from "../status";
import type { PendingApproval } from "./run";

const RISK_TONE: Record<RiskLevelView, StatusTone> = {
  READ_ONLY: "neutral",
  LOW: "planned",
  MODIFYING: "missing",
  HIGH_IMPACT: "blocked",
};

export interface ApprovalCardProps {
  request: PendingApproval;
  /** Without handlers the buttons are disabled: the card never decides on its own. */
  onApprove?: (id: string, alwaysAllow: boolean) => void;
  onDeny?: (id: string) => void;
}

/**
 * One pending tool call. Shows exactly what the core sent: the targets and details are data
 * (shown verbatim), the reasons are the policy engine's technical explanation.
 */
export function ApprovalCard({ request, onApprove, onDeny }: ApprovalCardProps) {
  const i18n = useI18n();
  const { t } = i18n;
  const titleId = useId();
  const [always, setAlways] = useState(false);
  const [sent, setSent] = useState(false);
  const preview = [...request.preview.targets, ...request.preview.details].join("\n");
  const toolTitle = i18n.toolTitle(request.tool, request.capability);

  return (
    <section className="approval" data-risk={request.risk} aria-labelledby={titleId} role="group">
      <header className="approval__head">
        <div>
          <p className="eyebrow">{t("approval.needed")}</p>
          <h3 id={titleId} className="approval__title">
            {toolTitle}
          </h3>
        </div>
        <StatusBadge tone={RISK_TONE[request.risk]} label={riskLabel(request.risk, i18n)} />
      </header>
      <p className="approval__summary">{t("approval.summary", { tool: toolTitle })}</p>
      {preview.length > 0 && (
        <pre className="approval__preview" aria-label={t("approval.previewLabel")}>
          {preview}
        </pre>
      )}
      <p className="approval__meta">
        <code>{request.capability}</code>
        {request.stepIdx !== null && <> · {t("approval.step", { n: request.stepIdx + 1 })}</>}
      </p>
      {request.reasons.length > 0 && (
        <details className="approval__reasons">
          <summary>{t("approval.reasons")}</summary>
          <ul>
            {request.reasons.map((r) => (
              <li key={r}>
                <code>{r}</code>
              </li>
            ))}
          </ul>
        </details>
      )}
      {request.canAlwaysAllow ? (
        <label className="approval__always">
          <input type="checkbox" checked={always} onChange={(e) => setAlways(e.target.checked)} />
          <span>{t("approval.alwaysAllow")}</span>
        </label>
      ) : (
        <p className="approval__meta">{t("approval.neverAlways")}</p>
      )}
      <div className="approval__actions">
        <Button
          variant="ghost"
          size="sm"
          disabled={!onDeny || sent}
          onClick={() => {
            setSent(true);
            onDeny?.(request.approvalId);
          }}
        >
          {t("approval.deny")}
        </Button>
        <Button
          variant="primary"
          size="sm"
          disabled={!onApprove || sent}
          onClick={() => {
            setSent(true);
            onApprove?.(request.approvalId, request.canAlwaysAllow && always);
          }}
        >
          {always ? t("approval.approveAlways") : t("approval.approveOnce")}
        </Button>
      </div>
    </section>
  );
}
