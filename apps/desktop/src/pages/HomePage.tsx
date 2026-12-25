import { Button, Card, EmptyState, Skeleton, StatusBadge } from "@hamza/ui";
import { formatClock, formatLongDate, greetingPeriod, timeZoneLabel, useNow } from "../clock";
import { pickCapabilities, useCore, type CoreState } from "../core";
import { AuditList } from "../components/AuditList";
import { SetupCard } from "../components/SetupCard";
import { CoreNotice } from "../components/CoreNotice";
import { ArrowRightIcon, PulseIcon, ShieldIcon } from "../components/icons";
import { useAskSession } from "../ask/session";
import { useI18n } from "../i18n";
import { Orb } from "../orb/Orb";
import { deriveOrbState } from "../orb/orbState";
import { useEffect, useState } from "react";
import { ipc, isTauri, type CapabilityView } from "../ipc";
import { SUMMON_KEYS } from "../settings/summonKeys";
import { hrefFor } from "../router";
import { LiveMetrics } from "../metrics/LiveMetrics";
import { useMic } from "../voice/mic";
import { useSpeech } from "../voice/speech";
import { requestSummon } from "../voice/summon";
import { countStatuses, groupByPlannedPhase, presentChain, presentStatus } from "../status";

export function HomePage() {
  const { state } = useCore();
  return (
    <div className="home">
      <Hero state={state} />
      {state.kind === "ready" && <SetupCard />}
      <div className="home__grid">
        <CapabilitiesCard state={state} />
        <MacMetricsCard state={state} />
        <ActivityCard state={state} />
        <RoadmapCard state={state} />
      </div>
    </div>
  );
}

function Hero({ state }: { state: CoreState }) {
  const i18n = useI18n();
  const { t, intlLocale } = i18n;
  const now = useNow("second");
  const { time, seconds } = formatClock(now, intlLocale);
  const { ask } = useAskSession();
  const mic = useMic();
  const speech = useSpeech();
  return (
    <section className="hero" aria-labelledby="hero-greeting">
      <div className="hero__clock">
        <p id="hero-greeting" className="hero__greeting">
          {t(`clock.greeting.${greetingPeriod(now.getHours())}`)}
        </p>
        <p className="hero__time">
          <time dateTime={now.toISOString()}>
            {time}
            <span className="hero__seconds">{seconds}</span>
          </time>
        </p>
        <p className="hero__date">{formatLongDate(now, intlLocale)}</p>
        <p className="hero__zone">{t("clock.zoneSource", { zone: timeZoneLabel(now, intlLocale) })}</p>
      </div>
      <div className="hero__voice">
        <Orb state={deriveOrbState(ask, mic.status.kind === "on", speech.status.kind === "playing")} quality="high" className="hero__orb" />
        {state.kind === "ready" &&
          (liveAvailable(state.capabilities) ? <TalkToHamza /> : <MicControl capabilities={state.capabilities} />)}
      </div>
      <dl className="hero__facts" aria-label={t("home.hero.facts")}>
        {state.kind === "ready" ? (
          <>
            <div>
              <dt>{t("home.hero.build")}</dt>
              <dd>
                {state.info.name} {state.info.version}
              </dd>
            </div>
            <SummonKey />
            <div>
              <dt>{t("home.hero.auditChain")}</dt>
              <dd>{presentChain(state.audit.chain, i18n).label}</dd>
            </div>
          </>
        ) : (
          <div>
            <dt>{t("home.hero.core")}</dt>
            <dd>
              {state.kind === "loading"
                ? t("home.hero.coreConnecting")
                : state.kind === "error"
                  ? t("home.hero.coreError")
                  : t("home.hero.coreNotConnected")}
            </dd>
          </div>
        )}
      </dl>
    </section>
  );
}

/** The global key that starts a conversation, so a new owner learns it. Nothing when it is off. */
function SummonKey() {
  const { t } = useI18n();
  const [keys, setKeys] = useState<string | null>(null);
  useEffect(() => {
    if (!isTauri()) return;
    void ipc
      .shellOptions()
      .then((s) => setKeys(SUMMON_KEYS.find((k) => k.key === s.summon)?.keys ?? null))
      .catch(() => undefined);
  }, []);
  if (keys === null) return null;
  return (
    <div>
      <dt>{t("home.hero.summon")}</dt>
      <dd>
        <kbd>{keys}</kbd>
      </dd>
    </div>
  );
}

function liveAvailable(capabilities: CapabilityView[]): boolean {
  return pickCapabilities(capabilities, ["voice.live"]).found[0]?.status.status === "available";
}

/** Opens the live conversation and starts it. */
function TalkToHamza() {
  const { t } = useI18n();
  return (
    <Button
      variant="primary"
      onClick={() => {
        window.location.hash = hrefFor("voice");
        requestSummon();
      }}
    >
      {t("live.start")}
    </Button>
  );
}

/** Mic on/off. Shown only when the registry says the mic capability is available. */
function MicControl({ capabilities }: { capabilities: CapabilityView[] }) {
  const { t, errorMessage } = useI18n();
  const { status, start, stop } = useMic();
  const cap = pickCapabilities(capabilities, ["voice.mic"]).found[0];
  if (cap?.status.status !== "available") return null;
  const on = status.kind === "on";
  return (
    <div className="mic">
      <Button
        variant={on ? "primary" : "ghost"}
        size="sm"
        aria-pressed={on}
        disabled={status.kind === "starting"}
        onClick={() => void (on ? stop() : start())}
      >
        {status.kind === "starting" ? t("mic.starting") : on ? t("mic.stop") : t("mic.start")}
      </Button>
      {status.kind === "on" && (
        <p className="mic__meta">
          {t("mic.device")} <span data-raw>{status.device}</span>
        </p>
      )}
      {status.kind === "on" && status.silentInput && (
        <p className="mic__warn" role="alert">
          {t("mic.silent")}
        </p>
      )}
      {status.kind === "error" && (
        <p className="mic__warn" role="alert">
          {errorMessage(status.code)}
        </p>
      )}
      {on && <p className="mic__meta">{t("mic.note")}</p>}
    </div>
  );
}

function Loading({ label, lines = 4 }: { label: string; lines?: number }) {
  return (
    <>
      <span className="sr-only">{label}</span>
      <Skeleton lines={lines} />
    </>
  );
}

function CapabilitiesCard({ state }: { state: CoreState }) {
  const { t } = useI18n();
  return (
    <Card
      title={t("home.capabilities.title")}
      description={t("home.capabilities.description")}
      busy={state.kind === "loading"}
      className="home__caps"
    >
      {state.kind === "loading" && <Loading label={t("home.capabilities.loading")} />}
      <CoreNotice state={state} subject="capabilities" />
      {state.kind === "ready" && <CapabilitySummary capabilities={state.capabilities} />}
    </Card>
  );
}

function CapabilitySummary({ capabilities }: { capabilities: CapabilityView[] }) {
  const { t } = useI18n();
  const counts = countStatuses(capabilities.map((c) => c.status));
  const segments = [
    { key: "available", label: t("status.available"), value: counts.available },
    { key: "missing", label: t("status.missing"), value: counts.missing },
    { key: "planned", label: t("status.plannedShort"), value: counts.planned },
    { key: "blocked", label: t("status.blocked"), value: counts.blocked },
  ] as const;
  const { capabilityTitle } = useI18n();
  const available = capabilities.filter((c) => c.status.status === "available");
  return (
    <div className="caps-summary">
      <p className="caps-summary__headline">
        <span className="caps-summary__big">{counts.available}</span>
        <span className="caps-summary__of">{t("home.capabilities.ofTotal", { total: counts.total })}</span>
      </p>
      <div className="meter" role="img" aria-label={segments.map((s) => t("home.capabilities.meterItem", { value: s.value, label: s.label })).join(", ")}>
        {segments.map((s) =>
          s.value > 0 ? (
            <span
              key={s.key}
              className={`meter__seg meter__seg--${s.key}`}
              style={{ flexGrow: s.value }}
              aria-hidden="true"
            />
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
      {available.length > 0 && (
        <div className="caps-summary__now">
          <p className="eyebrow">{t("home.capabilities.workingNow")}</p>
          <ul className="chip-list">
            {available.map((c) => (
              <li key={c.id} className="chip">
                <ShieldIcon size={14} /> {capabilityTitle(c.id, c.title)}
              </li>
            ))}
          </ul>
        </div>
      )}
      <a className="link-arrow" href={hrefFor("settings")}>
        {t("home.capabilities.registryLink")} <ArrowRightIcon size={14} />
      </a>
    </div>
  );
}

function MacMetricsCard({ state }: { state: CoreState }) {
  const { t } = useI18n();
  return (
    <Card title={t("home.metrics.title")} busy={state.kind === "loading"} className="home__metrics">
      {state.kind === "loading" && <Loading label={t("home.metrics.loading")} lines={3} />}
      <CoreNotice state={state} subject="macMetrics" />
      {state.kind === "ready" && <MetricsStatus capabilities={state.capabilities} />}
    </Card>
  );
}

function MetricsStatus({ capabilities }: { capabilities: CapabilityView[] }) {
  const i18n = useI18n();
  const { t } = i18n;
  const cap = pickCapabilities(capabilities, ["system.metrics"]).found[0];
  if (!cap) {
    return (
      <EmptyState
        title={t("common.notRegistered")}
        icon={<PulseIcon size={18} />}
        footer={<StatusBadge tone="neutral" label={t("common.notRegistered")} />}
      >
        <p>{t("home.metrics.notRegisteredBody")}</p>
      </EmptyState>
    );
  }
  const s = presentStatus(cap.status, cap, i18n);
  if (cap.status.status === "available") return <LiveMetrics />;
  return (
    <EmptyState
      title={t("home.metrics.notConnectedTitle")}
      icon={<PulseIcon size={18} />}
      footer={<StatusBadge tone={s.tone} label={s.label} />}
    >
      <p>
        {t("home.metrics.notConnectedBody", { description: i18n.capabilityDescription(cap.id, cap.description) })}
      </p>
      {s.detail && <p>{s.detail}</p>}
    </EmptyState>
  );
}

function ActivityCard({ state }: { state: CoreState }) {
  const i18n = useI18n();
  const { t, plural } = i18n;
  const audit = state.kind === "ready" ? state.audit : null;
  return (
    <Card
      title={t("home.activity.title")}
      description={audit ? plural("home.activity.records", audit.records) : undefined}
      aside={
        audit ? (
          <StatusBadge {...presentChain(audit.chain, i18n)} />
        ) : undefined
      }
      busy={state.kind === "loading"}
      className="home__activity"
    >
      {state.kind === "loading" && <Loading label={t("home.activity.loading")} />}
      <CoreNotice state={state} subject="activity" />
      {audit &&
        (audit.recent.length === 0 ? (
          <EmptyState title={t("home.activity.emptyTitle")}>
            <p>{t("home.activity.emptyBody")}</p>
          </EmptyState>
        ) : (
          <>
            <AuditList records={audit.recent.slice(0, 5)} maxHeight={300} />
            <a className="link-arrow" href={hrefFor("activity")}>
              {t("home.activity.open")} <ArrowRightIcon size={14} />
            </a>
          </>
        ))}
    </Card>
  );
}

function RoadmapCard({ state }: { state: CoreState }) {
  const { t } = useI18n();
  return (
    <Card
      title={t("home.roadmap.title")}
      description={t("home.roadmap.description")}
      busy={state.kind === "loading"}
      className="home__roadmap"
    >
      {state.kind === "loading" && <Loading label={t("home.roadmap.loading")} />}
      <CoreNotice state={state} subject="roadmap" />
      {state.kind === "ready" && <PhaseList capabilities={state.capabilities} />}
    </Card>
  );
}

function PhaseList({ capabilities }: { capabilities: CapabilityView[] }) {
  const { t, capabilityTitle } = useI18n();
  const groups = groupByPlannedPhase(capabilities);
  const blocked = capabilities.filter((c) => c.status.status === "blocked");
  if (groups.length === 0 && blocked.length === 0) {
    return <p className="muted">{t("home.roadmap.nothing")}</p>;
  }
  return (
    <ol className="phases">
      {groups.map((g) => (
        <li key={g.phase} className="phases__item">
          <span className="phases__badge">{t("home.roadmap.phase", { phase: g.phase })}</span>
          <span className="phases__names">{g.items.map((c) => capabilityTitle(c.id, c.title)).join(" · ")}</span>
        </li>
      ))}
      {blocked.length > 0 && (
        <li className="phases__item phases__item--blocked">
          <span className="phases__badge">{t("status.blocked")}</span>
          <span className="phases__names">{blocked.map((c) => capabilityTitle(c.id, c.title)).join(" · ")}</span>
        </li>
      )}
    </ol>
  );
}
