import { useId, type ReactNode } from "react";

export interface CardProps {
  title?: string;
  description?: string;
  /** Rendered at the end of the header row (e.g. a status badge). */
  aside?: ReactNode;
  children?: ReactNode;
  className?: string;
}

/** A titled region. When a title is given, the card is a labelled landmark. */
export function Card({ title, description, aside, children, className }: CardProps) {
  const titleId = useId();
  const classes = ["hz-card", className].filter(Boolean).join(" ");
  return (
    <section className={classes} aria-labelledby={title ? titleId : undefined}>
      {(title || aside) && (
        <header className="hz-card__header">
          <div>
            {title && (
              <h2 id={titleId} className="hz-card__title">
                {title}
              </h2>
            )}
            {description && <p className="hz-card__description">{description}</p>}
          </div>
          {aside}
        </header>
      )}
      {children}
    </section>
  );
}
