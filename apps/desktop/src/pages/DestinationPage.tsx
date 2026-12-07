import { EmptyState, Skeleton, StatusBadge } from "@hamza/ui";
import { pickCapabilities, useCore } from "../core";
import { CapabilityPanel } from "../components/CapabilityPanel";
import { PlugIcon } from "../components/icons";
import { useI18n } from "../i18n";
import type { Destination } from "../navigation";
import { combinedStatus, presentStatus } from "../status";

/**
 * Page for a destination whose feature is not built yet. Everything it states about
 * availability comes from the registry; the copy only describes intent.
 */
export function DestinationPage({ destination }: { destination: Destination }) {
  const { state } = useCore();
  const { t } = useI18n();
  return (
    <div className="stack">
      <p className="page__lead">{t(`destinations.${destination.id}.summary`)}</p>
      <section aria-label={t("destinationPage.status")} aria-busy={state.kind === "loading" || undefined}>
        {state.kind === "loading" ? (
          <>
            <span className="sr-only">{t("destinationPage.loading")}</span>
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
  const i18n = useI18n();
  const { t } = i18n;
  const name = t(`destinations.${destination.id}.title`);
  if (state.kind !== "ready") {
    return (
      <EmptyState
        title={t("destinationPage.unknownTitle")}
        icon={<PlugIcon size={18} />}
        level={2}
        footer={<StatusBadge tone="missing" label={t("status.missing")} />}
      >
        <p>{t("destinationPage.unknownBody", { name })}</p>
      </EmptyState>
    );
  }
  const { found } = pickCapabilities(state.capabilities, destination.capabilities);
  const status = combinedStatus(found.map((c) => c.status));
  if (!status) {
    return (
      <EmptyState
        title={t("destinationPage.notRegisteredTitle")}
        icon={<PlugIcon size={18} />}
        level={2}
        footer={<StatusBadge tone="neutral" label={t("common.notRegistered")} />}
      >
        <p>{t("destinationPage.notRegisteredBody", { name })}</p>
      </EmptyState>
    );
  }
  const owner = found.find((c) => c.status === status) ?? null;
  const s = presentStatus(status, owner, i18n);
  const title =
    status.status === "available"
      ? t("destinationPage.availableTitle", { name })
      : status.status === "planned"
        ? t("destinationPage.plannedTitle", { name, phase: status.phase })
        : status.status === "missing"
          ? t("destinationPage.missingTitle", { name })
          : t("destinationPage.blockedTitle", { name });
  const body =
    status.status === "available"
      ? t("destinationPage.availableBody")
      : status.status === "planned"
        ? t("destinationPage.plannedBody")
        : status.status === "missing"
          ? t("destinationPage.missingBody")
          : t("destinationPage.blockedBody");
  return (
    <EmptyState title={title} icon={<PlugIcon size={18} />} level={2} footer={<StatusBadge tone={s.tone} label={s.label} />}>
      <p>{body}</p>
      {s.detail && <p>{s.detail}</p>}
    </EmptyState>
  );
}
