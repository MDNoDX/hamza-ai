import type { ReactNode } from "react";

export interface EmptyStateProps {
  title: string;
  /** Decorative icon; hidden from assistive tech. */
  icon?: ReactNode;
  /** Explanation: why it is empty and what will fill it. */
  children?: ReactNode;
  /** Optional status badge or action row under the text. */
  footer?: ReactNode;
  /** Heading level for the title so pages keep a correct outline. */
  level?: 2 | 3;
  className?: string;
}

/** An honest "nothing here yet" panel. Never stands in for data with sample content. */
export function EmptyState({ title, icon, children, footer, level = 3, className }: EmptyStateProps) {
  const Heading = level === 2 ? "h2" : "h3";
  return (
    <div className={["hz-empty", className].filter(Boolean).join(" ")}>
      {icon && (
        <div className="hz-empty__icon" aria-hidden="true">
          {icon}
        </div>
      )}
      <Heading className="hz-empty__title">{title}</Heading>
      {children && <div className="hz-empty__body">{children}</div>}
      {footer && <div className="hz-empty__footer">{footer}</div>}
    </div>
  );
}
