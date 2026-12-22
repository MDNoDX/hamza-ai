import { Button, EmptyState, Skeleton, StatusBadge, type StatusTone } from "@hamza/ui";
import { useCallback, useEffect, useState } from "react";
import type { ModelRefView, ProviderView } from "@hamza/ipc-types";
import { ApprovalCard } from "../ask/ApprovalCard";
import { KEY_NOTICES, NewKeyButton } from "../ask/NewKeyButton";
import { Composer } from "../ask/Composer";
import { takeAskDraft } from "../ask/handoff";
import { HandsFree } from "../voice/HandsFree";
import { TalkButton } from "../voice/TalkButton";
import { useMic } from "../voice/mic";
import { ReadAloud } from "../voice/ReadAloud";
import { voiceTrace } from "../voice/trace";
import { useSpeech } from "../voice/speech";
import { MessageList } from "../ask/MessageList";
import { newId, useAskSession } from "../ask/session";
import { Orb } from "../orb/Orb";
import { deriveOrbState } from "../orb/orbState";
import { isRunning, type AskState, type PlanState, type ToolActivity } from "../ask/run";
import { errorCode, pickCapabilities, useCore, type CoreState } from "../core";
import { CoreNotice } from "../components/CoreNotice";
import { AskIcon, ShieldIcon } from "../components/icons";
import { useI18n, type I18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { DESTINATIONS } from "../navigation";
import { presentStatus } from "../status";

const CHAT_IDS = DESTINATIONS.ask.capabilities;

/** True when the registry says at least one chat capability is Available. */
export function chatAvailable(state: CoreState): boolean {
  if (state.kind !== "ready") return false;
  return pickCapabilities(state.capabilities, CHAT_IDS).found.some((c) => c.status.status === "available");
}

/** Why the composer cannot send, from the registry; `undefined` when chat is available. */
export function chatDisabledReason(state: CoreState, i18n: I18n): string | undefined {
  const { t } = i18n;
  if (state.kind === "loading") return t("ask.checking");
  if (state.kind !== "ready") return t("ask.noCore");
  const { found } = pickCapabilities(state.capabilities, CHAT_IDS);
  if (found.length === 0) return t("ask.noChat");
  if (chatAvailable(state)) return undefined;
  const parts = found.map((c) =>
    t("ask.part", {
      title: i18n.capabilityTitle(c.id, c.title),
      status: presentStatus(c.status, c, i18n).label,
    }),
  );
  return t("ask.notConnectedYet", { parts: parts.join(" · ") });
}

export function AskPage() {
  const { state } = useCore();
  const i18n = useI18n();
  const { ask, dispatch, conversationId, localOnly, setLocalOnly, model, setModel, restored } = useAskSession();
  const providers = useProviders(state.kind === "ready");
  const reason = chatDisabledReason(state, i18n);
  const running = isRunning(ask);
  const runId = ask.run.runId;
  const mic = useMic();
  const speech = useSpeech();
  const speaking = speech.status.kind === "playing";
  // Text handed over by another page (e.g. Documents → "Ask HAMZA") goes into the field once.
  const [dictated, setDictated] = useState<{ seq: number; text: string } | null>(() => {
    const draft = takeAskDraft();
    return draft ? { seq: 1, text: draft } : null;
  });
  const handsFreeReady =
    state.kind === "ready" &&
    pickCapabilities(state.capabilities, ["voice.live"]).found.some((c) => c.status.status === "available");

  const send = useCallback(
    (text: string) => {
      if (runId) {
        // Mid-run: the text becomes an instruction for the next safe point.
        dispatch({ type: "instruct", userId: newId("u"), text });
        void ipc.chatInstruct(runId, text).catch(() => undefined);
        return;
      }
      const id = newId("run");
      dispatch({ type: "send", runId: id, userId: newId("u"), assistantId: newId("a"), text });
      voiceTrace.sent(id);
      ipc
        .chatSend(
          {
            runId: id,
            conversationId: conversationId.current,
            text,
            locale: i18n.locale,
            localOnly,
            model: localOnly ? null : model,
          },
          (event) => {
            voiceTrace.chatEvent(id, event);
            dispatch({ type: "event", runId: id, event });
          },
        )
        .then((summary) => {
          // `done` normally arrives first; this covers a run that ended without one.
          if (summary.outcome === "error") {
            voiceTrace.runFailed(id);
            dispatch({ type: "failed", runId: id, code: summary.errorCode ?? "unknown", message: "" });
          }
        })
        .catch((error: unknown) => {
          voiceTrace.runFailed(id);
          dispatch({
            type: "failed",
            runId: id,
            code: errorCode(error),
            message: error instanceof Error ? error.message : String(error),
          });
        });
    },
    [runId, i18n.locale, localOnly, model, dispatch, conversationId],
  );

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
  return (
    <div className="ask">
      <Orb state={deriveOrbState(ask, mic.status.kind === "on", speaking)} quality="low" className="ask__orb" />
      <div className="ask__thread">
        {empty ? <AskWelcome state={state} /> : <MessageList messages={ask.conversation.messages} />}
      </div>
      <RunPanel ask={ask} />
      <div className="ask__composer">
        <ChatToolbar
          ask={ask}
          enabled={reason === undefined}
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
        <Composer
          {...(dictated ? { dictated } : {})}
          {...(reason === undefined && restored
            ? {
                voice: (
                  <>
                    {handsFreeReady && <HandsFree localOnly={localOnly} onSend={send} />}
                    <TalkButton
                      localOnly={localOnly}
                      onText={(text) => setDictated((d) => ({ seq: (d?.seq ?? 0) + 1, text }))}
                      onSend={send}
                    />
                  </>
                ),
              }
            : {})}
          {...(reason === undefined && restored ? { onSend: send } : {})}
          {...(reason === undefined ? {} : { disabledReason: reason })}
          {...(running ? { hint: i18n.t("ask.instructHint") } : {})}
        />
      </div>
    </div>
  );
}

/** Provider list for the model menu (only models the core says are usable now). */
function useProviders(enabled: boolean): ProviderView[] {
  const [providers, setProviders] = useState<ProviderView[]>([]);
  useEffect(() => {
    if (!enabled || !isTauri()) return;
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
  }, [enabled]);
  return providers;
}

interface ToolbarProps {
  ask: AskState;
  enabled: boolean;
  providers: ProviderView[];
  localOnly: boolean;
  onLocalOnly: (v: boolean) => void;
  model: ModelRefView | null;
  onModel: (m: ModelRefView | null) => void;
  onStop: () => void;
  onPause: () => void;
  onNew: (() => void) | undefined;
}

function ChatToolbar({ ask, enabled, providers, localOnly, onLocalOnly, model, onModel, onStop, onPause, onNew }: ToolbarProps) {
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

function RunPanel({ ask }: { ask: AskState }) {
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

function AskWelcome({ state }: { state: CoreState }) {
  const { t } = useI18n();
  const available = chatAvailable(state);
  return (
    <div className="ask-welcome">
      <div className="ask-welcome__mark" aria-hidden="true">
        <AskIcon size={26} />
      </div>
      <h2 className="ask-welcome__title">{available ? t("ask.readyTitle") : t("ask.welcomeTitle")}</h2>
      <p className="ask-welcome__lead">{available ? t("ask.readyLead") : t("ask.welcomeLead")}</p>
      <div className="ask-welcome__status" aria-busy={state.kind === "loading" || undefined}>
        {state.kind === "loading" && (
          <>
            <span className="sr-only">{t("ask.loading")}</span>
            <Skeleton lines={2} />
          </>
        )}
        <CoreNotice state={state} subject="chat" />
        {state.kind === "ready" && <ChatStatuses state={state} />}
      </div>
      <EmptyState title={t("ask.approvalsTitle")} icon={<ShieldIcon size={18} />}>
        <p>{t("ask.approvalsBody")}</p>
      </EmptyState>
    </div>
  );
}

function ChatStatuses({ state }: { state: Extract<CoreState, { kind: "ready" }> }) {
  const i18n = useI18n();
  const { found, unknown } = pickCapabilities(state.capabilities, CHAT_IDS);
  return (
    <ul className="chat-status">
      {found.map((cap) => {
        const s = presentStatus(cap.status, cap, i18n);
        return (
          <li key={cap.id} className="chat-status__item">
            <div>
              <p className="chat-status__title">{i18n.capabilityTitle(cap.id, cap.title)}</p>
              <p className="chat-status__desc">{s.detail ?? i18n.capabilityDescription(cap.id, cap.description)}</p>
            </div>
            <StatusBadge tone={s.tone} label={s.label} />
          </li>
        );
      })}
      {unknown.map((id) => (
        <li key={id} className="chat-status__item">
          <p className="chat-status__title">
            <code>{id}</code>
          </p>
          <StatusBadge tone="neutral" label={i18n.t("common.notRegistered")} />
        </li>
      ))}
    </ul>
  );
}
