export type StatusTone = "available" | "missing" | "planned" | "blocked" | "neutral";

export interface StatusBadgeProps {
  tone: StatusTone;
  /** Visible text. Status is never conveyed by color alone. */
  label: string;
  title?: string;
}

export function StatusBadge({ tone, label, title }: StatusBadgeProps) {
  return (
    <span className={`hz-badge hz-badge--${tone}`} title={title} data-tone={tone}>
      <span className="hz-badge__dot" aria-hidden="true" />
      {label}
    </span>
  );
}
