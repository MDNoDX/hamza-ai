import { useId } from "react";

/**
 * HAMZA mark: an "H" whose crossbar is an arch, with a spark above — a gateway with a light.
 * Same geometry as assets/brand/hamza-icon.svg (the app icon source).
 */
export function BrandMark({ size = 32, title }: { size?: number; title?: string }) {
  const gradientId = useId();
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      role={title ? "img" : undefined}
      aria-label={title}
      aria-hidden={title ? undefined : true}
      focusable="false"
    >
      <defs>
        <linearGradient id={gradientId} x1="8" y1="8" x2="56" y2="56" gradientUnits="userSpaceOnUse">
          <stop offset="0" stopColor="#6f8bff" />
          <stop offset="0.55" stopColor="#a597ff" />
          <stop offset="1" stopColor="#d08bff" />
        </linearGradient>
      </defs>
      <g fill={`url(#${gradientId})`}>
        <rect x="13" y="16" width="9" height="36" rx="4.5" />
        <rect x="42" y="16" width="9" height="36" rx="4.5" />
        <path d="M32 6.5 34 12l5.5 2-5.5 2-2 5.5-2-5.5-5.5-2 5.5-2z" />
      </g>
      <path
        d="M17.5 43c3.5-8.5 9-12.5 14.5-12.5s11 4 14.5 12.5"
        fill="none"
        stroke={`url(#${gradientId})`}
        strokeWidth="6"
        strokeLinecap="round"
      />
    </svg>
  );
}
