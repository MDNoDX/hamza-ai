import { Button, StatusBadge, type StatusTone } from "@hamza/ui";
import { useEffect, useId, useRef, useState } from "react";
import type { RiskLevelView } from "@hamza/ipc-types";
import { useI18n } from "../i18n";
import { riskLabel } from "../status";
import type { PendingApproval } from "./run";

/** Make line breaks and other control characters in a target visible (no spoofed lines). */
export function visibleTarget(target: string): string {
  return target.replace(/[\u0000-\u001f\u007f-\u009f\u2028\u2029\u200b-\u200f\u202a-\u202e\u2066-\u2069]/gu, (c) =>
    c === "\n" ? "⏎" : `\\u{${(c.codePointAt(0) ?? 0).toString(16)}}`,
  );
}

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
  const actions = useRef<HTMLDivElement>(null);
  // The run panel scrolls: bring the decision buttons into view when the card appears.
  useEffect(() => {
    actions.current?.scrollIntoView?.({ block: "nearest" });
  }, []);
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
      {request.preview.targets.length > 0 && (
        <div className="approval__section">
          <p className="approval__label">{t("approval.targets")}</p>
          <ul className="approval__targets" aria-label={t("approval.targets")}>
            {request.preview.targets.map((target, i) => (
              <li key={`${i}-${target}`}>
                <code>{visibleTarget(target)}</code>
              </li>
            ))}
          </ul>
        </div>
      )}
      {request.preview.details.length > 0 && (
        <div className="approval__section">
          <p className="approval__label">{t("approval.details")}</p>
          <pre className="approval__preview" aria-label={t("approval.previewLabel")}>
            {request.preview.details.join("\n")}
          </pre>
        </div>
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
      <div className="approval__actions" ref={actions}>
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
