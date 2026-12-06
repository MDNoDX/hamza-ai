import { useVirtualizer } from "@tanstack/react-virtual";
import { useRef, type ReactNode } from "react";

export interface VirtualListProps<T> {
  items: readonly T[];
  getKey: (item: T, index: number) => string | number;
  renderItem: (item: T, index: number) => ReactNode;
  /** Accessible name of the list. */
  label: string;
  /** Estimated row height in px; rows are measured after render. */
  estimateSize?: number;
  /** Gap between rows in px. */
  gap?: number;
  /** Class on the scroll container. Give it a CSS height, or pass `maxHeight`. */
  className?: string;
  /** Grow with the content up to this many px, then scroll. */
  maxHeight?: number;
  /** Keep the newest rows in view as items are appended (chat logs). */
  anchorToEnd?: boolean;
  /** Live-region politeness for streaming content; omit for static lists. */
  live?: "polite";
}

/**
 * Virtualized, dynamically measured list. Only visible rows are mounted; rows carry
 * aria-setsize/aria-posinset so assistive tech still knows the full length.
 */
export function VirtualList<T>({
  items,
  getKey,
  renderItem,
  label,
  estimateSize = 56,
  gap = 0,
  className,
  anchorToEnd = false,
  live,
  maxHeight,
}: VirtualListProps<T>) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const virtualizer = useVirtualizer({
    count: items.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => estimateSize,
    getItemKey: (index) => {
      const item = items[index];
      return item === undefined ? index : getKey(item, index);
    },
    gap,
    overscan: 6,
    ...(anchorToEnd ? { anchorTo: "end" as const, followOnAppend: true } : {}),
  });

  return (
    <div
      ref={scrollRef}
      className={["hz-vlist", className].filter(Boolean).join(" ")}
      role={live ? "log" : undefined}
      aria-live={live}
      tabIndex={0}
      aria-label={live ? label : undefined}
      style={maxHeight === undefined ? undefined : { height: Math.min(virtualizer.getTotalSize(), maxHeight) }}
    >
      <div role="list" aria-label={label} className="hz-vlist__inner" style={{ height: virtualizer.getTotalSize() }}>
        {virtualizer.getVirtualItems().map((row) => {
          const item = items[row.index];
          if (item === undefined) return null;
          return (
            <div
              key={row.key}
              role="listitem"
              aria-setsize={items.length}
              aria-posinset={row.index + 1}
              data-index={row.index}
              ref={virtualizer.measureElement}
              className="hz-vlist__row"
              style={{ transform: `translateY(${row.start}px)` }}
            >
              {renderItem(item, row.index)}
            </div>
          );
        })}
      </div>
    </div>
  );
}
