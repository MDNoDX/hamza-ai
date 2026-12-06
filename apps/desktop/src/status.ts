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
