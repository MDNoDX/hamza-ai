import { Button, Card, EmptyState, Skeleton, StatusBadge } from "@hamza/ui";
import { useEffect, useState } from "react";
import { Composer, useInsert } from "../ask/Composer";
import { isRunning } from "../ask/run";
import { useSend } from "../ask/send";
import { useAskSession } from "../ask/session";
import { Starters } from "../ask/Starters";
import { formatClock, formatLongDate, greetingPeriod, useNow } from "../clock";
import { AuditList } from "../components/AuditList";
import { CoreNotice } from "../components/CoreNotice";
import { ArrowRightIcon, PulseIcon } from "../components/icons";
import { ProviderProblem, useProviderProblem, useRestingLabel, type Problem } from "../components/ProviderProblem";
import { SetupCard } from "../components/SetupCard";
import { chatAvailable, pickCapabilities, useCore, type CoreState } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri, type CapabilityView } from "../ipc";
import { LiveMetrics } from "../metrics/LiveMetrics";
import { DESTINATIONS, type DestinationId } from "../navigation";
import { Orb } from "../orb/Orb";
import { deriveOrbState } from "../orb/orbState";
import { hrefFor } from "../router";
import { SUMMON_KEYS } from "../settings/summonKeys";
import { presentChain, presentStatus } from "../status";
import { useMic } from "../voice/mic";
import { useSpeech } from "../voice/speech";
import { requestSummon } from "../voice/summon";

type Ready = Extract<CoreState, { kind: "ready" }>;

/** Ask first; then the pages people open most, and what the computer and HAMZA are doing. */
export function HomePage() {
  const { state } = useCore();
  const { t } = useI18n();
  const ready = state.kind === "ready" ? state : null;
  const canAsk = chatAvailable(state);
  const problem = useProviderProblem();
  return (
    <div className="home">
      <section className={ready && !canAsk ? "hero hero--waiting" : "hero"} aria-labelledby="hero-greeting">
        <div className="hero__main">
          <Greeting />
          {state.kind === "loading" && (
            <>
              <span className="sr-only">{t("home.loading")}</span>
              <Skeleton lines={3} />
            </>
          )}
          <CoreNotice state={state} subject="thisBuild" />
          {canAsk && <AskHere problem={problem} />}
        </div>
        <HeroOrb live={ready !== null && canAsk && liveAvailable(ready.capabilities)} problem={problem} />
      </section>
      {ready && !canAsk && (
        <>
          <SetupCard language />
          <div>
            <Starters />
          </div>
        </>
      )}
      {ready && (
        <>
          <QuickLinks state={ready} withModel={canAsk} />
          <div className="home__grid">
            <ActivityCard state={ready} />
            <Card title={t("home.metrics.title")}>
              <MetricsStatus capabilities={ready.capabilities} />
            </Card>
          </div>
        </>
      )}
    </div>
  );
}

function Greeting() {
  const { t, intlLocale } = useI18n();
  const now = useNow("minute");
  return (
    <div>
      <h2 id="hero-greeting" className="hero__greeting">
        {t(`clock.greeting.${greetingPeriod(now.getHours())}`)}
      </h2>
      <p className="hero__date">
        <time dateTime={now.toISOString()}>{formatClock(now, intlLocale).time}</time>
        <span>{formatLongDate(now, intlLocale)}</span>
      </p>
    </div>
  );
}

/** The chat field. What is sent here goes on in the same conversation on the chat page. */
function AskHere({ problem }: { problem: Problem | null }) {
  const { t } = useI18n();
  const { ask, restored } = useAskSession();
  const send = useSend();
  const [insert, add] = useInsert();
  return (
    <div className="hero__ask">
      <ProviderProblem problem={problem} />
      <Composer
        {...(insert ? { insert } : {})}
        answersSummon={false}
        {...(restored
          ? {
              onSend: (text: string) => {
                send(text);
                window.location.hash = hrefFor("ask");
              },
            }
          : {})}
        {...(isRunning(ask) ? { hint: t("ask.instructHint") } : {})}
      />
      <Starters onPick={add} />
    </div>
  );
}

function HeroOrb({ live, problem }: { live: boolean; problem: Problem | null }) {
  const { t } = useI18n();
  const { ask } = useAskSession();
  const mic = useMic();
  const speech = useSpeech();
  const resting = useRestingLabel(problem);
  return (
    <div className="hero__voice">
      <Orb
        state={resting ? "sleep" : deriveOrbState(ask, mic.status.kind === "on", speech.status.kind === "playing")}
        {...(resting ? { label: resting } : {})}
        quality="high"
        className="hero__orb"
      />
      {live && (
        <>
          <Button
            onClick={() => {
              window.location.hash = hrefFor("voice");
              requestSummon();
            }}
          >
            {t("home.ask.voice")}
          </Button>
          <SummonKey />
        </>
      )}
    </div>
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
    <p className="hero__summon">
      {t("home.ask.summon")} <kbd>{keys}</kbd>
    </p>
  );
}

function liveAvailable(capabilities: CapabilityView[]): boolean {
  return pickCapabilities(capabilities, ["voice.live"]).found[0]?.status.status === "available";
}

const QUICK: readonly DestinationId[] = ["documents", "reminders", "research", "storage", "files", "gif"];

/** Pages people open most. A page whose main capability does not work says so here already. */
function QuickLinks({ state, withModel }: { state: Ready; withModel: boolean }) {
  const i18n = useI18n();
  const { t } = i18n;
  return (
    <Card title={t(withModel ? "home.tools.title" : "home.tools.withoutModel")}>
      <ul className="tiles">
        {QUICK.map((id) => {
          const cap = pickCapabilities(state.capabilities, DESTINATIONS[id].capabilities.slice(0, 1)).found[0];
          const status = cap && cap.status.status !== "available" ? presentStatus(cap.status, cap, i18n) : null;
          return (
            <li key={id}>
              <a className="tile" href={hrefFor(id)}>
                <span className="tile__title">{t(`destinations.${id}.title`)}</span>
                <span className="muted">{t(`destinations.${id}.summary`)}</span>
                {status && <StatusBadge tone={status.tone} label={status.label} />}
              </a>
            </li>
          );
        })}
      </ul>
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

function ActivityCard({ state }: { state: Ready }) {
  const i18n = useI18n();
  const { t, plural } = i18n;
  const { audit } = state;
  return (
    <Card
      title={t("home.activity.title")}
      description={plural("home.activity.records", audit.records)}
      aside={<StatusBadge {...presentChain(audit.chain, i18n)} />}
    >
      {audit.recent.length === 0 ? (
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
      )}
    </Card>
  );
}
