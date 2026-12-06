import type { StatusTone } from "@hamza/ui";
import type { CapabilityStatusView } from "@hamza/ipc-types";

export interface StatusPresentation {
  tone: StatusTone;
  label: string;
  /** Extra detail for the user, e.g. which dependency is missing. */
  detail: string | null;
}

function missingDetail(missing: string[]): string | null {
  return missing.length > 0 ? `Needs ${missing.join(", ")}` : null;
}

/** Map a registry status to what the UI may show. Never claims more than the registry. */
export function presentStatus(status: CapabilityStatusView): StatusPresentation {
  switch (status.status) {
    case "available":
      return { tone: "available", label: "Available", detail: null };
    case "missing":
      return { tone: "missing", label: "Not connected", detail: missingDetail(status.missing) };
    case "planned":
      return {
        tone: "planned",
        label: `Planned · Phase ${status.phase}`,
        detail: missingDetail(status.missing),
      };
    case "blocked":
      return { tone: "blocked", label: "Unavailable", detail: status.reason };
  }
}

export type StatusKind = CapabilityStatusView["status"];

export interface StatusCounts {
  available: number;
  missing: number;
  planned: number;
  blocked: number;
  total: number;
}

/** Real counts from the registry snapshot — the only "metrics" Home shows about HAMZA. */
export function countStatuses(statuses: readonly CapabilityStatusView[]): StatusCounts {
  const counts: StatusCounts = { available: 0, missing: 0, planned: 0, blocked: 0, total: statuses.length };
  for (const s of statuses) counts[s.status] += 1;
  return counts;
}

export interface PhaseGroup<T> {
  phase: number;
  items: T[];
}

/** Planned capabilities grouped by roadmap phase, ascending. Non-planned items are skipped. */
export function groupByPlannedPhase<T extends { status: CapabilityStatusView }>(items: readonly T[]): PhaseGroup<T>[] {
  const groups = new Map<number, T[]>();
  for (const item of items) {
    if (item.status.status !== "planned") continue;
    const list = groups.get(item.status.phase) ?? [];
    list.push(item);
    groups.set(item.status.phase, list);
  }
  return [...groups.entries()].sort(([a], [b]) => a - b).map(([phase, list]) => ({ phase, items: list }));
}

/** The status that best describes a destination backed by several capabilities. */
export function combinedStatus(statuses: readonly CapabilityStatusView[]): CapabilityStatusView | null {
  if (statuses.length === 0) return null;
  const available = statuses.find((s) => s.status === "available");
  if (available) return available;
  const missing = statuses.find((s) => s.status === "missing");
  if (missing) return missing;
  const planned = statuses
    .filter((s): s is Extract<CapabilityStatusView, { status: "planned" }> => s.status === "planned")
    .sort((a, b) => a.phase - b.phase)[0];
  if (planned) return planned;
  return statuses[0] ?? null;
}

export const RISK_LABEL: Record<string, string> = {
  READ_ONLY: "Read-only",
  LOW: "Low risk",
  MODIFYING: "Modifies data",
  HIGH_IMPACT: "High impact",
};

export const NETWORK_LABEL: Record<string, string> = {
  offline: "Works offline",
  optional: "Network optional",
  required: "Needs network",
};
