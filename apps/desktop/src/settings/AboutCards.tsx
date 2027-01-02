import { Card } from "@hamza/ui";
import { CapabilityList } from "../components/CapabilityList";
import type { CoreState } from "../core";
import { useI18n } from "../i18n";
import type { CapabilityView } from "../ipc";
import { countStatuses, groupByPlannedPhase } from "../status";

type Ready = Extract<CoreState, { kind: "ready" }>;

export function BuildCard({ state }: { state: Ready }) {
  const { t } = useI18n();
  const { info } = state;
  return (
    <Card title={t("settings.build.title")}>
      <dl className="facts">
        <dt>{t("settings.build.app")}</dt>
        <dd>
          {info.name} {info.version}
        </dd>
        <dt>{t("settings.build.schema")}</dt>
        <dd>{`v${info.schemaVersion}`}</dd>
        <dt>{t("settings.build.journal")}</dt>
        <dd>{info.journalMode.toUpperCase()}</dd>
        <dt>{t("settings.build.fts")}</dt>
        <dd>{info.fts5 ? t("settings.build.ftsOn") : t("settings.build.ftsOff")}</dd>
        <dt>{t("settings.build.dataDir")}</dt>
        <dd>
          <code>{info.dataDir}</code>
        </dd>
      </dl>
    </Card>
  );
}

/** Every capability this build knows, counted from the registry; nothing is claimed by hand. */
export function RegistryCard({ capabilities }: { capabilities: CapabilityView[] }) {
  const { t } = useI18n();
  return (
    <Card title={t("settings.registry.title")} description={t("settings.registry.description")} className="settings__wide">
      <Counts capabilities={capabilities} />
      <CapabilityList capabilities={capabilities} label={t("settings.registry.listLabel")} className="settings__registry" />
    </Card>
  );
}

function Counts({ capabilities }: { capabilities: CapabilityView[] }) {
  const { t } = useI18n();
  const counts = countStatuses(capabilities.map((c) => c.status));
  const segments = [
    { key: "available", label: t("status.available"), value: counts.available },
    { key: "missing", label: t("status.missing"), value: counts.missing },
    { key: "planned", label: t("status.plannedShort"), value: counts.planned },
    { key: "blocked", label: t("status.blocked"), value: counts.blocked },
  ] as const;
  return (
    <div className="caps-summary">
      <p className="caps-summary__headline">
        <span className="caps-summary__big">{counts.available}</span>
        <span className="caps-summary__of">{t("settings.registry.ofTotal", { total: counts.total })}</span>
      </p>
      <div
        className="meter"
        role="img"
        aria-label={segments.map((s) => t("settings.registry.meterItem", { value: s.value, label: s.label })).join(", ")}
      >
        {segments.map((s) =>
          s.value > 0 ? (
            <span key={s.key} className={`meter__seg meter__seg--${s.key}`} style={{ flexGrow: s.value }} aria-hidden="true" />
          ) : null,
        )}
      </div>
      <ul className="legend">
        {segments.map((s) => (
          <li key={s.key} className={`legend__item legend__item--${s.key}`}>
            <span className="legend__dot" aria-hidden="true" />
            <span className="legend__value">{s.value}</span> {s.label}
          </li>
        ))}
      </ul>
    </div>
  );
}

export function RoadmapCard({ capabilities }: { capabilities: CapabilityView[] }) {
  const { t, capabilityTitle } = useI18n();
  const groups = groupByPlannedPhase(capabilities);
  const blocked = capabilities.filter((c) => c.status.status === "blocked");
  return (
    <Card title={t("settings.roadmap.title")} description={t("settings.roadmap.description")}>
      {groups.length === 0 && blocked.length === 0 ? (
        <p className="muted">{t("settings.roadmap.nothing")}</p>
      ) : (
        <ol className="phases">
          {groups.map((g) => (
            <li key={g.phase} className="phases__item">
              <span className="phases__badge">{t("settings.roadmap.phase", { phase: g.phase })}</span>
              <span className="phases__names">{g.items.map((c) => capabilityTitle(c.id, c.title)).join(", ")}</span>
            </li>
          ))}
          {blocked.length > 0 && (
            <li className="phases__item phases__item--blocked">
              <span className="phases__badge">{t("status.blocked")}</span>
              <span className="phases__names">{blocked.map((c) => capabilityTitle(c.id, c.title)).join(", ")}</span>
            </li>
          )}
        </ol>
      )}
    </Card>
  );
}
