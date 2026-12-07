import { Card, Skeleton, StatusBadge } from "@hamza/ui";
import { pickCapabilities, useCore } from "../core";
import { CapabilityRow } from "./CapabilityList";
import { useI18n } from "../i18n";
import { CoreNotice } from "./CoreNotice";

/**
 * Registry status for the capabilities behind one destination. Ids the registry does not
 * know are shown as "not registered" — never as available.
 */
export function CapabilityPanel({ ids, title }: { ids: readonly string[]; title?: string }) {
  const { state } = useCore();
  const { t } = useI18n();
  if (ids.length === 0) return null;
  return (
    <Card
      title={title ?? t("destinationPage.panelTitle")}
      description={t("destinationPage.panelDescription")}
      busy={state.kind === "loading"}
      className="cap-panel"
    >
      {state.kind === "loading" && (
        <>
          <span className="sr-only">{t("destinationPage.panelLoading")}</span>
          <Skeleton lines={ids.length * 2} />
        </>
      )}
      <CoreNotice state={state} subject="capabilities" />
      {state.kind === "ready" && <PanelRows ids={ids} all={state.capabilities} />}
    </Card>
  );
}

function PanelRows({ ids, all }: { ids: readonly string[]; all: Parameters<typeof pickCapabilities>[0] }) {
  const { t } = useI18n();
  const { found, unknown } = pickCapabilities(all, ids);
  return (
    <ul className="cap-panel__list">
      {found.map((cap) => (
        <li key={cap.id}>
          <CapabilityRow cap={cap} />
        </li>
      ))}
      {unknown.map((id) => (
        <li key={id}>
          <div className="cap-row" data-status="unknown">
            <div className="cap-row__text">
              <p className="cap-row__title">
                <code className="cap-row__id">{id}</code>
              </p>
              <p className="cap-row__desc">{t("destinationPage.panelUnregistered")}</p>
            </div>
            <StatusBadge tone="neutral" label={t("common.notRegistered")} />
          </div>
        </li>
      ))}
    </ul>
  );
}
