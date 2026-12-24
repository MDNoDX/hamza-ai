import { Button, Card } from "@hamza/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import type { VoiceModelView, VoiceSettingsView } from "@hamza/ipc-types";
import { isRunning, type AskState } from "../ask/run";
import { useSend } from "../ask/send";
import { useAskSession } from "../ask/session";
import { CoreNotice } from "../components/CoreNotice";
import { errorCode, useCore } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { Orb } from "../orb/Orb";
import { deriveOrbState } from "../orb/orbState";
import { hrefFor } from "../router";
import { spokenCommand } from "../voice/commands";
import { useMic } from "../voice/mic";
import { useSpeech } from "../voice/speech";
import { onSummon } from "../voice/summon";
import { voiceTrace } from "../voice/trace";
import { useHandsFree } from "../voice/useHandsFree";
import { chatDisabledReason, RunPanel } from "./AskPage";

/** A conversation nobody speaks in ends by itself, so the microphone is not left open. */
const IDLE_END_MS = 3 * 60_000;

type LiveState = "off" | "starting" | "listening" | "hearing" | "transcribing" | "thinking" | "speaking" | "approval";

/** Live voice: one button starts a spoken conversation; HAMZA listens, answers aloud, listens again. */
export function LivePage() {
  const { state } = useCore();
  const i18n = useI18n();
  const { t, errorMessage } = i18n;
  const { ask, localOnly, setLocalOnly, restored } = useAskSession();
  const mic = useMic();
  const speech = useSpeech();
  const send = useSend();
  const [settings, setSettings] = useState<VoiceSettingsView | null>(null);
  const [idleEnded, setIdleEnded] = useState(false);
  const reason = chatDisabledReason(state, i18n);
  const runId = ask.run.runId;

  const refresh = useCallback(() => {
    if (!isTauri()) return;
    void ipc
      .voiceSettings()
      .then(setSettings)
      .catch(() => undefined);
  }, []);
  useEffect(refresh, [refresh]);

  /** Said while HAMZA was still answering: that answer is cancelled, then this is sent. */
  const next = useRef<string | null>(null);
  const end = useRef<() => void>(() => undefined);

  const onText = (text: string) => {
    const command = spokenCommand(text);
    if (command) {
      voiceTrace.transcribed(null);
      next.current = null;
      if (runId) void ipc.chatCancel(runId);
      void speech.stop();
      if (command === "end") end.current();
      return;
    }
    if (runId && !acting(ask)) {
      next.current = next.current ? `${next.current} ${text}` : text;
      void ipc.chatCancel(runId);
      return;
    }
    // While HAMZA does something on the Mac, words are an instruction, never a silent cancel.
    send(text, { spoken: true });
  };
  useEffect(() => {
    if (runId || !next.current) return;
    const text = next.current;
    next.current = null;
    send(text, { spoken: true });
  }, [runId, send]);

  const listen = useHandsFree({ localOnly, onText, conversation: true });
  const { phase, error, start, stop } = listen;
  const on = phase !== "off";
  end.current = () => {
    next.current = null;
    void speech.stop();
    stop();
  };

  // Read each reply aloud, from its first sentences. Not while the owner is speaking.
  const { follow } = speech;
  const messages = ask.conversation.messages;
  const last = messages[messages.length - 1];
  const reply = last?.role === "assistant" ? last : undefined;
  const answering = useRef<string | null>(null);
  if (runId) answering.current = ask.run.assistantId;
  const canSpeak = settings?.tts != null;
  const talking = phase === "hearing" || phase === "transcribing";
  useEffect(() => {
    if (!on || !reply || reply.id !== answering.current) return;
    if (reply.status === "error" || reply.status === "cancelled") {
      follow(reply.id, reply.text, localOnly, "ended");
      voiceTrace.replyNotSpoken();
    } else if (!canSpeak) {
      if (reply.status === "complete") voiceTrace.replyNotSpoken();
    } else if (!talking && reply.text.trim() !== "") {
      follow(reply.id, reply.text, localOnly, reply.status === "streaming" ? "streaming" : "complete");
    }
  }, [on, reply, canSpeak, talking, follow, localOnly]);

  const speaking = speech.status.kind === "playing" || speech.status.kind === "preparing";
  const live: LiveState =
    phase === "off" || phase === "starting"
      ? phase
      : talking
        ? phase
        : ask.run.approvals.length > 0
          ? "approval"
          : speech.status.kind === "playing"
            ? "speaking"
            : isRunning(ask) || speaking
              ? "thinking"
              : "listening";

  const quiet = live === "listening";
  useEffect(() => {
    if (!quiet) return;
    const timer = window.setTimeout(() => {
      setIdleEnded(true);
      end.current();
    }, IDLE_END_MS);
    return () => window.clearTimeout(timer);
  }, [quiet]);

  const ready = reason === undefined && restored && settings?.asr != null;
  const begin = () => {
    setIdleEnded(false);
    // Only a head start: if it fails, the first turn reports the real problem.
    ipc.chatWarm(i18n.locale, localOnly).catch(() => undefined);
    void start();
  };

  // The "call HAMZA" key: start, or interrupt HAMZA and listen.
  const summoned = useRef<() => boolean>(() => false);
  summoned.current = () => {
    if (!ready) return false;
    if (speaking) void speech.stop();
    else if (!on) begin();
    return true;
  };
  const [called, setCalled] = useState(false);
  useEffect(() => onSummon("handsFree", () => !summoned.current() && setCalled(true)), []);
  useEffect(() => {
    // Called before the settings were read.
    if (!called || !ready) return;
    setCalled(false);
    summoned.current();
  }, [called, ready]);

  if (state.kind !== "ready") return <CoreNotice state={state} subject="chat" />;
  if (settings && (!settings.asr || !settings.tts) && !on) {
    return (
      <div className="live">
        <VoiceSetup settings={settings} onSaved={setSettings} />
        {settings.asr && <StartButton disabled={!ready} onStart={begin} />}
      </div>
    );
  }
  const heard = [...messages].reverse().find((m) => m.role === "user");
  const problem = error ?? (speech.status.kind === "error" ? speech.status.code : null) ?? (mic.status.kind === "error" ? mic.status.code : null);
  return (
    <div className="live">
      <Orb state={deriveOrbState(ask, on, speech.status.kind === "playing")} quality="high" className="live__orb" />
      <p className="live__state" role="status">
        {t(`live.state.${live}`)}
      </p>
      <div className="live__actions">
        {on ? (
          <>
            {speaking && (
              <Button variant="secondary" onClick={() => void speech.stop()}>
                {t("live.interrupt")}
              </Button>
            )}
            <Button variant={speaking ? "ghost" : "secondary"} onClick={() => end.current()}>
              {t("live.end")}
            </Button>
          </>
        ) : (
          <StartButton disabled={!ready} onStart={begin} />
        )}
      </div>
      {reason && <p className="live__note">{reason}</p>}
      {problem && (
        <p className="live__warn" role="alert">
          {errorMessage(problem)}
        </p>
      )}
      {mic.status.kind === "on" && mic.status.silentInput && (
        <p className="live__warn" role="alert">
          {t("mic.silent")}
        </p>
      )}
      {idleEnded && !on && <p className="live__note">{t("live.idleEnded")}</p>}
      {heard && (
        <div className="live__captions">
          <p className="live__heard">
            <span className="live__who">{t("messages.you")}</span> {heard.text}
          </p>
          {reply && reply.text !== "" && (
            <p className="live__reply">
              <span className="live__who">{t("messages.assistant")}</span> {reply.text}
            </p>
          )}
          {reply?.status === "error" && (
            <p className="live__warn" role="alert">
              {errorMessage(reply.errorCode ?? "unknown")}
            </p>
          )}
        </div>
      )}
      <RunPanel ask={ask} />
      <footer className="live__foot">
        <label className="chat-toolbar__check">
          <input type="checkbox" checked={localOnly} disabled={isRunning(ask)} onChange={(e) => setLocalOnly(e.target.checked)} />
          <span>{t("ask.localOnly")}</span>
        </label>
        <p className="live__note">{t("live.hint")}</p>
        <p className="live__note">
          {settings?.asr && settings.tts && t("live.models", { asr: nameOf(settings.options, settings.asr), tts: nameOf(settings.ttsOptions, settings.tts) })}{" "}
          <a href={hrefFor("settings")}>{t("live.change")}</a> · <a href={hrefFor("ask")}>{t("live.fullText")}</a>
        </p>
      </footer>
    </div>
  );
}

function acting(ask: AskState): boolean {
  return ask.run.tools.length > 0 || ask.run.approvals.length > 0 || ask.run.plan !== null;
}

type Choice = { provider: string; model: string };

function nameOf(options: VoiceModelView[], c: Choice): string {
  return options.find((o) => o.provider === c.provider && o.model === c.model)?.modelName ?? c.model;
}

function StartButton({ disabled, onStart }: { disabled: boolean; onStart: () => void }) {
  const { t } = useI18n();
  return (
    <Button variant="primary" disabled={disabled} onClick={onStart}>
      {t("live.start")}
    </Button>
  );
}

/** Best pair to offer: one provider for both directions, with its key already saved. */
export function suggestVoice(s: VoiceSettingsView): { asr: VoiceModelView; tts: VoiceModelView } | null {
  const usable = (o: VoiceModelView) => o.cloud && o.keyPresent;
  for (const asr of s.options.filter(usable)) {
    const tts = s.ttsOptions.find((o) => usable(o) && o.provider === asr.provider);
    if (tts) return { asr, tts };
  }
  const asr = s.options.find(usable);
  const tts = s.ttsOptions.find(usable);
  return asr && tts ? { asr, tts } : null;
}

/** Voice is not set up: one button turns on both directions and says what leaves the Mac. */
function VoiceSetup({ settings, onSaved }: { settings: VoiceSettingsView; onSaved: (s: VoiceSettingsView) => void }) {
  const { t, errorMessage } = useI18n();
  const [error, setError] = useState<string | null>(null);
  const pair = suggestVoice(settings);
  const save = async () => {
    if (!pair) return;
    setError(null);
    try {
      let s = settings;
      if (!s.asr) s = await ipc.voiceSetAsr({ provider: pair.asr.provider, model: pair.asr.model });
      if (!s.tts) s = await ipc.voiceSetTts({ provider: pair.tts.provider, model: pair.tts.model });
      onSaved(s);
    } catch (e) {
      setError(errorCode(e));
    }
  };
  return (
    <Card title={t("live.setup.title")} description={t("live.setup.lead")} className="setup">
      {pair ? (
        <>
          <p>{t("live.setup.offer", {
              asr: `${pair.asr.modelName} (${pair.asr.providerName})`,
              tts: `${pair.tts.modelName} (${pair.tts.providerName})`,
            })}</p>
          {(pair.asr.mayTrainOnData || pair.tts.mayTrainOnData) && <p className="live__warn">{t("voice.trains")}</p>}
        </>
      ) : (
        <p>{t("live.setup.noKey")}</p>
      )}
      {error && (
        <p className="live__warn" role="alert">
          {errorMessage(error)}
        </p>
      )}
      <div className="setup__actions">
        {pair && (
          <Button variant="primary" size="sm" onClick={() => void save()}>
            {t("live.setup.enable")}
          </Button>
        )}
        <a href={hrefFor("settings")}>{t("live.setup.settings")}</a>
      </div>
    </Card>
  );
}
