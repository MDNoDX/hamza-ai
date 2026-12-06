import { Card, EmptyState, Skeleton, StatusBadge } from "@hamza/ui";
import { formatClock, formatLongDate, greeting, timeZoneLabel, useNow } from "../clock";
import { pickCapabilities, useCore, type CoreState } from "../core";
import { AuditList } from "../components/AuditList";
import { CoreNotice } from "../components/CoreNotice";
import { ArrowRightIcon, PulseIcon, ShieldIcon } from "../components/icons";
import type { CapabilityView } from "../ipc";
import { hrefFor } from "../router";
import { countStatuses, groupByPlannedPhase, presentStatus } from "../status";

export function HomePage() {
  const { state } = useCore();
  return (
    <div className="home">
      <Hero state={state} />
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
  const now = useNow("second");
  const { time, seconds } = formatClock(now);
  return (
    <section className="hero" aria-labelledby="hero-greeting">
      <div className="hero__clock">
        <p id="hero-greeting" className="hero__greeting">
          {greeting(now.getHours())}
        </p>
        <p className="hero__time">
          <time dateTime={now.toISOString()}>
            {time}
            <span className="hero__seconds">{seconds}</span>
          </time>
        </p>
        <p className="hero__date">{formatLongDate(now)}</p>
        <p className="hero__zone">{timeZoneLabel(now)} · from your Mac's clock</p>
      </div>
      <dl className="hero__facts" aria-label="This build">
        {state.kind === "ready" ? (
          <>
            <div>
              <dt>Build</dt>
              <dd>
                {state.info.name} {state.info.version}
              </dd>
            </div>
            <div>
              <dt>Database</dt>
              <dd>
                Schema v{state.info.schemaVersion} · {state.info.journalMode.toUpperCase()} ·{" "}
                {state.info.fts5 ? "FTS5" : "no FTS5"}
              </dd>
            </div>
            <div>
              <dt>Audit chain</dt>
              <dd>{state.audit.chain.state === "valid" ? "Verified" : `Broken at #${state.audit.chain.at_seq}`}</dd>
            </div>
          </>
        ) : (
          <div>
            <dt>Core</dt>
            <dd>
              {state.kind === "loading"
                ? "Connecting…"
                : state.kind === "error"
                  ? "Error — see below"
                  : "Not connected"}
            </dd>
          </div>
        )}
      </dl>
    </section>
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
  return (
    <Card
      title="Capabilities"
      description="Counted from the capability registry. Nothing is shown as working until it is."
      busy={state.kind === "loading"}
      className="home__caps"
    >
      {state.kind === "loading" && <Loading label="Loading capabilities…" />}
      <CoreNotice state={state} subject="capabilities" />
      {state.kind === "ready" && <CapabilitySummary capabilities={state.capabilities} />}
    </Card>
  );
}

function CapabilitySummary({ capabilities }: { capabilities: CapabilityView[] }) {
  const counts = countStatuses(capabilities.map((c) => c.status));
  const segments = [
    { key: "available", label: "Available", value: counts.available },
    { key: "missing", label: "Not connected", value: counts.missing },
    { key: "planned", label: "Planned", value: counts.planned },
    { key: "blocked", label: "Unavailable", value: counts.blocked },
  ] as const;
  const available = capabilities.filter((c) => c.status.status === "available");
  return (
    <div className="caps-summary">
      <p className="caps-summary__headline">
        <span className="caps-summary__big">{counts.available}</span>
        <span className="caps-summary__of">of {counts.total} available</span>
      </p>
      <div className="meter" role="img" aria-label={segments.map((s) => `${s.value} ${s.label}`).join(", ")}>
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
          <p className="eyebrow">Working now</p>
          <ul className="chip-list">
            {available.map((c) => (
              <li key={c.id} className="chip">
                <ShieldIcon size={14} /> {c.title}
              </li>
            ))}
          </ul>
        </div>
      )}
      <a className="link-arrow" href={hrefFor("settings")}>
        Full registry in Settings <ArrowRightIcon size={14} />
      </a>
    </div>
  );
}

function MacMetricsCard({ state }: { state: CoreState }) {
  return (
    <Card title="Mac metrics" busy={state.kind === "loading"} className="home__metrics">
      {state.kind === "loading" && <Loading label="Loading metrics status…" lines={3} />}
      <CoreNotice state={state} subject="Mac metrics" />
      {state.kind === "ready" && <MetricsStatus capabilities={state.capabilities} />}
    </Card>
  );
}

function MetricsStatus({ capabilities }: { capabilities: CapabilityView[] }) {
  const cap = pickCapabilities(capabilities, ["system.metrics"]).found[0];
  if (!cap) {
    return (
      <EmptyState title="Not registered" icon={<PulseIcon size={18} />} footer={<StatusBadge tone="neutral" label="Not registered" />}>
        <p>This build's registry has no metrics capability.</p>
      </EmptyState>
    );
  }
  const s = presentStatus(cap.status);
  if (cap.status.status === "available") {
    // Phase 5 replaces this with live readings from the metrics command.
    return (
      <EmptyState title="Metrics capability is available" icon={<PulseIcon size={18} />} footer={<StatusBadge tone={s.tone} label={s.label} />}>
        <p>This screen does not read metrics yet.</p>
      </EmptyState>
    );
  }
  return (
    <EmptyState
      title="Not connected yet"
      icon={<PulseIcon size={18} />}
      footer={<StatusBadge tone={s.tone} label={s.label} />}
    >
      <p>{cap.description} HAMZA does not measure these yet, so no numbers are shown.</p>
      {s.detail && <p>{s.detail}</p>}
    </EmptyState>
  );
}

function ActivityCard({ state }: { state: CoreState }) {
  const audit = state.kind === "ready" ? state.audit : null;
  return (
    <Card
      title="Recent activity"
      description={audit ? `${audit.records} append-only ${audit.records === 1 ? "record" : "records"}` : undefined}
      aside={
        audit ? (
          <StatusBadge
            tone={audit.chain.state === "valid" ? "available" : "blocked"}
            label={audit.chain.state === "valid" ? "Chain verified" : "Chain broken"}
          />
        ) : undefined
      }
      busy={state.kind === "loading"}
      className="home__activity"
    >
      {state.kind === "loading" && <Loading label="Loading activity…" />}
      <CoreNotice state={state} subject="activity" />
      {audit &&
        (audit.recent.length === 0 ? (
          <EmptyState title="No activity yet">
            <p>Actions HAMZA takes will be recorded here.</p>
          </EmptyState>
        ) : (
          <>
            <AuditList records={audit.recent.slice(0, 5)} maxHeight={300} />
            <a className="link-arrow" href={hrefFor("activity")}>
              Open activity <ArrowRightIcon size={14} />
            </a>
          </>
        ))}
    </Card>
  );
}

function RoadmapCard({ state }: { state: CoreState }) {
  return (
    <Card
      title="Coming next"
      description="Planned capabilities by roadmap phase, as the registry reports them."
      busy={state.kind === "loading"}
      className="home__roadmap"
    >
      {state.kind === "loading" && <Loading label="Loading roadmap…" />}
      <CoreNotice state={state} subject="the roadmap" />
      {state.kind === "ready" && <PhaseList capabilities={state.capabilities} />}
    </Card>
  );
}

function PhaseList({ capabilities }: { capabilities: CapabilityView[] }) {
  const groups = groupByPlannedPhase(capabilities);
  const blocked = capabilities.filter((c) => c.status.status === "blocked");
  if (groups.length === 0 && blocked.length === 0) {
    return <p className="muted">Nothing is planned in this build's registry.</p>;
  }
  return (
    <ol className="phases">
      {groups.map((g) => (
        <li key={g.phase} className="phases__item">
          <span className="phases__badge">Phase {g.phase}</span>
          <span className="phases__names">{g.items.map((c) => c.title).join(" · ")}</span>
        </li>
      ))}
      {blocked.length > 0 && (
        <li className="phases__item phases__item--blocked">
          <span className="phases__badge">Unavailable</span>
          <span className="phases__names">{blocked.map((c) => c.title).join(" · ")}</span>
        </li>
      )}
    </ol>
  );
}
