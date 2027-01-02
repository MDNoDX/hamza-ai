import { Button, Skeleton, StatusBadge, type StatusTone } from "@hamza/ui";
import { useEffect, useState } from "react";
import type { ModelRefView, ProviderView } from "@hamza/ipc-types";
import { ApprovalCard } from "../ask/ApprovalCard";
import { KEY_NOTICES, NewKeyButton } from "../ask/NewKeyButton";
import { Composer, useInsert } from "../ask/Composer";
import { takeAskDraft } from "../ask/handoff";
import { HandsFree } from "../voice/HandsFree";
import { TalkButton } from "../voice/TalkButton";
import { useMic } from "../voice/mic";
import { MicProblem } from "../voice/MicProblem";
import { ReadAloud } from "../voice/ReadAloud";
import { useSpeech } from "../voice/speech";
import { MessageList } from "../ask/MessageList";
import { newId, useAskSession } from "../ask/session";
import { useSend } from "../ask/send";
import { Starters } from "../ask/Starters";
import { Orb } from "../orb/Orb";
import { deriveOrbState } from "../orb/orbState";
import { isRunning, type AskState, type PlanState, type ToolActivity } from "../ask/run";
import { chatAvailable, modelPlace, pickCapabilities, useCore, type CoreState, type ModelPlace } from "../core";
import { CoreNotice } from "../components/CoreNotice";
import { ProviderProblem, useProviderProblem, useRestingLabel, type Problem } from "../components/ProviderProblem";
import { SetupCard } from "../components/SetupCard";
import { useI18n, type I18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { DESTINATIONS } from "../navigation";

/** Why the composer cannot send, from the registry; `undefined` when chat is available. */
export function chatDisabledReason(state: CoreState, i18n: I18n): string | undefined {
  const { t } = i18n;
  if (state.kind === "loading") return t("ask.checking");
  if (state.kind !== "ready") return t("ask.noCore");
  if (chatAvailable(state)) return undefined;
  const { found } = pickCapabilities(state.capabilities, DESTINATIONS.ask.capabilities);
  return t(found.length === 0 ? "ask.noChat" : "ask.noModel");
}

export function AskPage() {
  const { state } = useCore();
  const i18n = useI18n();
  const { ask, dispatch, conversationId, localOnly, setLocalOnly, model, setModel, restored } = useAskSession();
  const providers = useProviders(modelPlace(state));
  const reason = chatDisabledReason(state, i18n);
  const running = isRunning(ask);
  const runId = ask.run.runId;
  const mic = useMic();
  const speech = useSpeech();
  const speaking = speech.status.kind === "playing";
  // Text handed over by another page (e.g. Documents → "Ask HAMZA") goes into the field once.
  const [insert, add] = useInsert(useState(takeAskDraft)[0]);
  const handsFreeReady =
    state.kind === "ready" &&
    pickCapabilities(state.capabilities, ["voice.live"]).found.some((c) => c.status.status === "available");

  const send = useSend();

  const stop = () => {
    if (runId) void ipc.chatCancel(runId);
  };
  const togglePause = () => {
    if (!runId) return;
    const paused = !ask.run.paused;
    dispatch({ type: "paused", paused });
    void ipc.chatPause(runId, paused);
  };
  const newConversation = () => {
    void ipc.chatReset(conversationId.current).catch(() => undefined);
    conversationId.current = newId("conv");
    dispatch({ type: "reset" });
  };

  const empty = ask.conversation.messages.length === 0;
  const problem = useProviderProblem();
  const resting = useRestingLabel(problem);
  const approval = ask.run.approvals[0];
  const canSend = reason === undefined && restored;
  return (
    <div className="ask" data-approval={approval ? "" : undefined}>
      <Orb
        state={resting && !running ? "sleep" : deriveOrbState(ask, mic.status.kind === "on", speaking)}
        {...(resting && !running ? { label: resting } : {})}
        quality="low"
        className="ask__orb"
      />
      <p className="sr-only" role="status">
        {approval ? i18n.t("ask.approvalWaiting", { tool: i18n.toolTitle(approval.tool, approval.capability) }) : ""}
      </p>
      {/* Focusable, so the keyboard can scroll it. */}
      <div className="ask__thread" role="region" aria-label={i18n.t("ask.thread")} tabIndex={0}>
        {empty ? (
          <AskWelcome state={state} problem={problem} onPick={add} />
        ) : (
          <MessageList messages={ask.conversation.messages} onRetry={canSend && !running ? (text) => send(text) : undefined} />
        )}
      </div>
      <RunPanel ask={ask} />
      <div className="ask__composer">
        <div className="ask__tools">
          <ChatToolbar
            ask={ask}
            enabled={reason === undefined}
            place={modelPlace(state)}
            providers={providers}
            localOnly={localOnly}
            onLocalOnly={setLocalOnly}
            model={model}
            onModel={setModel}
            onStop={stop}
            onPause={togglePause}
            onNew={empty ? undefined : newConversation}
          />
          {reason === undefined && <ReadAloud ask={ask} localOnly={localOnly} />}
        </div>
        <MicProblem />
        <Composer
          {...(insert ? { insert } : {})}
          {...(canSend
            ? {
                voice: (
                  <>
                    {handsFreeReady && <HandsFree localOnly={localOnly} onSend={(text) => send(text)} />}
                    <TalkButton
                      localOnly={localOnly}
                      onText={(text) => add({ text })}
                      onSend={(text) => send(text)}
                    />
                  </>
                ),
              }
            : {})}
          {...(canSend ? { onSend: (text: string) => send(text) } : {})}
          {...(reason === undefined ? {} : { disabledReason: reason })}
          {...(running ? { hint: i18n.t("ask.instructHint") } : {})}
        />
      </div>
    </div>
  );
}

/** Provider list for the model menu (only models the core says are usable now). */
function useProviders(place: ModelPlace): ProviderView[] {
  const [providers, setProviders] = useState<ProviderView[]>([]);
  useEffect(() => {
    if (place === "none" || !isTauri()) return;
    let cancelled = false;
    void ipc
      .providersList()
      .then((list) => {
        if (!cancelled) setProviders(list);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [place]);
  return providers;
}

interface ToolbarProps {
  ask: AskState;
  enabled: boolean;
  place: ModelPlace;
  providers: ProviderView[];
  localOnly: boolean;
  onLocalOnly: (v: boolean) => void;
  model: ModelRefView | null;
  onModel: (m: ModelRefView | null) => void;
  onStop: () => void;
  onPause: () => void;
  onNew: (() => void) | undefined;
}

function ChatToolbar({ ask, enabled, place, providers, localOnly, onLocalOnly, model, onModel, onStop, onPause, onNew }: ToolbarProps) {
  const { t } = useI18n();
  const running = isRunning(ask);
  const shown = ask.run.model ?? ask.lastModel;
  const options = providers
    .filter((p) => p.usable)
    .flatMap((p) =>
      p.models
        .filter((m) => p.locality === "cloud" || m.installed)
        .map((m) => ({ value: `${p.id}\u0000${m.id}`, label: `${p.displayName} · ${m.displayName}`, ref: { provider: p.id, model: m.id } })),
    );
  // The next question stays on this computer: by the owner's choice, or as the last one did.
  const local =
    localOnly ||
    place === "local" ||
    (model ? providers.some((p) => p.id === model.provider && p.locality === "local") : shown?.local === true && shown.provider !== "hamza");
  const selected = model ? `${model.provider}\u0000${model.model}` : "";
  return (
    <div className="chat-toolbar">
      <div className="chat-toolbar__options">
        <label className="chat-toolbar__check">
          <input
            type="checkbox"
            checked={localOnly}
            disabled={!enabled || running}
            onChange={(e) => onLocalOnly(e.target.checked)}
          />
          <span>{t("ask.localOnly")}</span>
        </label>
        <label className="chat-toolbar__select">
          <span className="sr-only">{t("ask.modelLabel")}</span>
          <select
            value={selected}
            disabled={!enabled || running || localOnly}
            onChange={(e) => onModel(options.find((o) => o.value === e.target.value)?.ref ?? null)}
          >
            <option value="">{t("ask.modelAuto")}</option>
            {options.map((o) => (
              <option key={o.value} value={o.value}>
                {o.label}
              </option>
            ))}
          </select>
        </label>
        {shown && (
          <span className="chat-toolbar__model" aria-live="polite">
            {shown.provider === "hamza" && shown.model === "instant"
              ? t("ask.servedInstant")
              : t(shown.local ? "ask.servedLocal" : "ask.servedCloud", { model: shown.model })}
          </span>
        )}
      </div>
      {enabled && local && <p className="chat-toolbar__note">{t("ask.localQuality")}</p>}
      <div className="chat-toolbar__actions">
        {running ? (
          <>
            <Button variant="ghost" size="sm" onClick={onPause}>
              {ask.run.paused ? t("ask.resume") : t("ask.pause")}
            </Button>
            <Button variant="secondary" size="sm" onClick={onStop}>
              {t("ask.stop")}
            </Button>
          </>
        ) : (
          onNew && (
            <Button variant="ghost" size="sm" onClick={onNew}>
              {t("ask.newConversation")}
            </Button>
          )
        )}
      </div>
    </div>
  );
}

/** Tool activity, plan, notices and approval cards of the current run. */
export function RunPanel({ ask }: { ask: AskState }) {
  const { t, errorMessage } = useI18n();
  const { run } = ask;
  const respond = (id: string, approve: boolean, always: boolean) => {
    if (run.runId) void ipc.approvalRespond(run.runId, id, approve, always);
  };
  const visible = run.notices.length > 0 || run.approvals.length > 0 || run.tools.length > 0 || run.plan !== null;
  if (!visible) return null;
  return (
    <div className="run-panel" aria-label={t("ask.runPanel")}>
      {run.notices.map((n, i) => (
        <p key={`${n.code}-${i}`} className="run-notice" role="status">
          {t(`notices.${n.code}` as Parameters<typeof t>[0], { provider: n.provider ?? "" })}
          {KEY_NOTICES.has(n.code) && n.provider && <NewKeyButton provider={n.provider} />}
        </p>
      ))}
      {run.plan && <PlanView plan={run.plan} />}
      {run.tools.length > 0 && (
        <ul className="tool-activity" aria-label={t("ask.toolActivity")}>
          {run.tools.map((tool) => (
            <ToolRow key={tool.callId} tool={tool} errorText={tool.errorCode ? errorMessage(tool.errorCode) : null} />
          ))}
        </ul>
      )}
      {run.approvals.map((a) => (
        <ApprovalCard
          key={a.approvalId}
          request={a}
          onApprove={(id, always) => respond(id, true, always)}
          onDeny={(id) => respond(id, false, false)}
        />
      ))}
    </div>
  );
}

const TOOL_TONE: Record<ToolActivity["state"], StatusTone> = {
  proposed: "planned",
  running: "planned",
  ok: "available",
  failed: "blocked",
  denied: "missing",
};

function ToolRow({ tool, errorText }: { tool: ToolActivity; errorText: string | null }) {
  const i18n = useI18n();
  return (
    <li className="tool-activity__item">
      <span>{i18n.toolTitle(tool.tool, "")}</span>
      <StatusBadge tone={TOOL_TONE[tool.state]} label={i18n.t(`ask.toolState.${tool.state}`)} />
      {errorText && <span className="tool-activity__error">{errorText}</span>}
    </li>
  );
}

const STEP_TONE: Record<string, StatusTone> = {
  pending: "neutral",
  running: "planned",
  waiting_approval: "missing",
  succeeded: "available",
  failed: "blocked",
  skipped: "neutral",
  cancelled: "neutral",
};

function PlanView({ plan }: { plan: PlanState }) {
  const i18n = useI18n();
  const { t } = i18n;
  const done = plan.steps.filter((s) => s.status === "succeeded").length;
  return (
    <section className="plan" aria-label={t("ask.plan.label")}>
      <header className="plan__head">
        <p className="eyebrow">{t("ask.plan.title")}</p>
        <p className="plan__progress">{t("ask.plan.progress", { done, total: plan.steps.length })}</p>
      </header>
      <p className="plan__goal">{plan.goal}</p>
      <progress className="plan__bar" max={plan.steps.length} value={done} aria-label={t("ask.plan.label")} />
      <ol className="plan__steps">
        {plan.steps.map((s) => (
          <li key={s.idx} className="plan__step" data-status={s.status}>
            <span className="plan__step-title">{s.title}</span>
            <span className="plan__step-tool">{i18n.toolTitle(s.tool, "")}</span>
            <StatusBadge tone={STEP_TONE[s.status] ?? "neutral"} label={t(`ask.stepState.${s.status}`)} />
          </li>
        ))}
      </ol>
    </section>
  );
}

function AskWelcome({ state, problem, onPick }: { state: CoreState; problem: Problem | null; onPick: NonNullable<Parameters<typeof Starters>[0]["onPick"]> }) {
  const { t } = useI18n();
  if (state.kind === "loading") {
    return (
      <div className="ask-welcome" aria-busy>
        <Skeleton lines={3} />
      </div>
    );
  }
  if (state.kind !== "ready") {
    return (
      <div className="ask-welcome">
        <CoreNotice state={state} subject="chat" />
      </div>
    );
  }
  if (!chatAvailable(state)) return <SetupCard />;
  return (
    <div className="ask-welcome">
      <h2 className="ask-welcome__title">{t("ask.readyTitle")}</h2>
      <p className="ask-welcome__lead">{t("ask.readyLead")}</p>
      <ProviderProblem problem={problem} />
      <Starters onPick={onPick} />
      <p className="ask-welcome__note">{t("ask.approvalsBody")}</p>
    </div>
  );
}
