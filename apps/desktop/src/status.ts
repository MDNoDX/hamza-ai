import type { StatusTone } from "@hamza/ui";
import type { CapabilityStatusView, ChainView, DependencyView } from "@hamza/ipc-types";
import type { I18n } from "./i18n";

export interface StatusPresentation {
  tone: StatusTone;
  label: string;
  /** Extra detail for the user, e.g. which dependency is missing. */
  detail: string | null;
}

function missingDetail(missing: readonly DependencyView[], i18n: I18n): string | null {
  if (missing.length === 0) return null;
  return i18n.t("status.needs", { list: missing.map((d) => i18n.formatDependency(d)).join(", ") });
}

/** Map a registry status to what the UI may show. Never claims more than the registry. */
export function presentStatus(status: CapabilityStatusView, cap: { id: string } | null, i18n: I18n): StatusPresentation {
  switch (status.status) {
    case "available":
      return { tone: "available", label: i18n.t("status.available"), detail: null };
    case "missing":
      return { tone: "missing", label: i18n.t("status.missing"), detail: missingDetail(status.missing, i18n) };
    case "planned":
      return {
        tone: "planned",
        label: i18n.t("status.planned", { phase: status.phase }),
        detail: missingDetail(status.missing, i18n),
      };
    case "blocked":
      return {
        tone: "blocked",
        label: i18n.t("status.blocked"),
        detail: cap ? i18n.blockedReason(cap.id, status.reason) : status.reason,
      };
  }
}

/** Audit chain integrity: only `valid` is presented as healthy. */
export function presentChain(chain: ChainView, i18n: I18n): { tone: StatusTone; label: string } {
  const { t } = i18n;
  switch (chain.state) {
    case "valid":
      return { tone: "available", label: t("audit.chain.valid") };
    case "broken":
      return { tone: "blocked", label: t("audit.chain.broken", { seq: chain.at_seq }) };
    case "truncated":
      return {
        tone: "blocked",
        label: t("audit.chain.truncated", { anchored: chain.anchored_seq, last: chain.last_seq }),
      };
    case "anchor_mismatch":
      return { tone: "blocked", label: t("audit.chain.anchor_mismatch", { seq: chain.at_seq }) };
    case "anchor_missing":
      return { tone: "blocked", label: t("audit.chain.anchor_missing", { records: chain.records }) };
    case "anchor_unavailable":
      return { tone: "missing", label: t("audit.chain.anchor_unavailable") };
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

export function riskLabel(risk: string, i18n: I18n): string {
  return i18n.tryT(`risk.${risk}`) ?? risk;
}

export function networkLabel(network: string, i18n: I18n): string {
  return i18n.tryT(`network.${network}`) ?? network;
}
