import { EmptyState, Skeleton, StatusBadge } from "@hamza/ui";
import { pickCapabilities, useCore } from "../core";
import { CapabilityPanel } from "../components/CapabilityPanel";
import { PlugIcon } from "../components/icons";
import type { Destination } from "../navigation";
import { combinedStatus, presentStatus } from "../status";

/**
 * Page for a destination whose feature is not built yet. Everything it states about
 * availability comes from the registry; the copy only describes intent.
 */
export function DestinationPage({ destination }: { destination: Destination }) {
  const { state } = useCore();
  return (
    <div className="stack">
      <p className="page__lead">{destination.summary}</p>
      <section aria-label="Status" aria-busy={state.kind === "loading" || undefined}>
        {state.kind === "loading" ? (
          <>
            <span className="sr-only">Loading status…</span>
            <Skeleton height="120px" />
          </>
        ) : (
          <DestinationStatus destination={destination} />
        )}
      </section>
      <CapabilityPanel ids={destination.capabilities} />
    </div>
  );
}

function DestinationStatus({ destination }: { destination: Destination }) {
  const { state } = useCore();
  if (state.kind !== "ready") {
    return (
      <EmptyState title="Status unknown" icon={<PlugIcon size={18} />} level={2} footer={<StatusBadge tone="missing" label="Not connected" />}>
        <p>Without the HAMZA core this window cannot tell what {destination.title} can do. Nothing here works yet.</p>
      </EmptyState>
    );
  }
  const { found } = pickCapabilities(state.capabilities, destination.capabilities);
  const status = combinedStatus(found.map((c) => c.status));
  if (!status) {
    return (
      <EmptyState title="Not registered" icon={<PlugIcon size={18} />} level={2} footer={<StatusBadge tone="neutral" label="Not registered" />}>
        <p>No capability for {destination.title} is registered in this build.</p>
      </EmptyState>
    );
  }
  const s = presentStatus(status);
  const title =
    status.status === "available"
      ? `${destination.title} has a working capability`
      : status.status === "planned"
        ? `${destination.title} is planned for Phase ${status.phase}`
        : status.status === "missing"
          ? `${destination.title} is not connected`
          : `${destination.title} is unavailable`;
  const body =
    status.status === "available"
      ? "The registry reports a capability here as available. Its screen arrives with the feature's phase."
      : status.status === "planned"
        ? "It is not built yet. This page will fill in when the registry marks it available — until then nothing here pretends to work."
        : status.status === "missing"
          ? "Something it depends on is missing on this Mac."
          : "It will not be offered on this hardware or license.";
  return (
    <EmptyState title={title} icon={<PlugIcon size={18} />} level={2} footer={<StatusBadge tone={s.tone} label={s.label} />}>
      <p>{body}</p>
      {s.detail && <p>{s.detail}</p>}
    </EmptyState>
  );
}
