export interface SkeletonProps {
  /** Number of text lines to suggest. */
  lines?: number;
  /** CSS height for a single block instead of lines (e.g. "120px"). */
  height?: string;
  className?: string;
}

/**
 * Loading placeholder. Purely decorative: the region that owns it must set `aria-busy` and
 * provide a text status for screen readers.
 */
export function Skeleton({ lines = 3, height, className }: SkeletonProps) {
  const classes = ["hz-skeleton", className].filter(Boolean).join(" ");
  if (height) {
    return <div className={classes} aria-hidden="true" data-skeleton="block" style={{ height }} />;
  }
  return (
    <div className="hz-skeleton-lines" aria-hidden="true" data-skeleton="lines">
      {Array.from({ length: lines }, (_, i) => (
        <div key={i} className={classes} style={{ width: i === lines - 1 && lines > 1 ? "60%" : "100%" }} />
      ))}
    </div>
  );
}
