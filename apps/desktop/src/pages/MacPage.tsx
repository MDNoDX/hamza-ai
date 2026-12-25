import { Card } from "@hamza/ui";
import { ArrowRightIcon } from "../components/icons";
import { CoreNotice } from "../components/CoreNotice";
import { pickCapabilities, useCore } from "../core";
import { useI18n } from "../i18n";
import { LiveMetrics } from "../metrics/LiveMetrics";
import { hrefFor } from "../router";
import { DESTINATIONS } from "../navigation";
import { DestinationPage } from "./DestinationPage";

const TOOLS = ["storage", "files", "apps"] as const;

/** The computer at a glance: live readings, and the pages that act on it. */
export function MacPage() {
  const { state } = useCore();
  const { t } = useI18n();
  if (state.kind !== "ready") return <CoreNotice state={state} subject="macMetrics" />;
  const metrics = pickCapabilities(state.capabilities, ["system.metrics"]).found[0];
  if (metrics?.status.status !== "available") return <DestinationPage destination={DESTINATIONS.mac} />;
  return (
    <div className="stack">
      <p className="page__lead">{t("destinations.mac.summary")}</p>
      <Card title={t("home.metrics.title")}>
        <LiveMetrics />
      </Card>
      <ul className="tiles">
        {TOOLS.map((id) => (
          <li key={id}>
            <a className="tile" href={hrefFor(id)}>
              <span className="tile__title">
                {t(`destinations.${id}.title`)} <ArrowRightIcon size={14} />
              </span>
              <span className="muted">{t(`destinations.${id}.summary`)}</span>
            </a>
          </li>
        ))}
      </ul>
    </div>
  );
}
