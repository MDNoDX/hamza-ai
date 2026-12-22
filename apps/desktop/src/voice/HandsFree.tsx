import { Button } from "@hamza/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc, type ListenEventView } from "../ipc";
import { useMic } from "./mic";
import { useSpeech } from "./speech";
import { onSummon } from "./summon";
import { voiceTrace } from "./trace";

type Phase =
  | { kind: "off" }
  | { kind: "starting" }
  | { kind: "listening" }
  | { kind: "woke" }
  | { kind: "hearing" }
  | { kind: "transcribing" };

/**
 * Hands-free mode for the Ask page: the native side detects the end of each sentence (Silero
 * VAD on the Mac) and sends the turn to the chosen speech-to-text model; the text is sent as a
 * message. HAMZA does not listen while it reads aloud. Listening stops when the page is left.
 */
export function HandsFree({ localOnly, onSend }: { localOnly: boolean; onSend: (text: string) => void }) {
  const { t, errorMessage } = useI18n();
  const mic = useMic();
  const speech = useSpeech();
  const [phase, setPhase] = useState<Phase>({ kind: "off" });
  const [error, setError] = useState<string | null>(null);
  const generation = useRef(0);
  const [wake, setWake] = useState(false);
  const send = useRef(onSend);
  send.current = onSend;

  const onEvent = useCallback((gen: number, e: ListenEventView) => {
    if (gen !== generation.current) return;
    switch (e.event) {
      case "speech_started":
        setError(null);
        setPhase({ kind: "hearing" });
        return;
      case "transcribing":
        voiceTrace.speechEnded();
        setPhase({ kind: "transcribing" });
        return;
      case "transcript": {
        const text = e.data.text.trim();
        setPhase({ kind: "listening" });
        if (!text) {
          voiceTrace.transcribed(null);
          setError("no_speech");
          return;
        }
        voiceTrace.transcribed({ asrMs: e.data.asrMs, audioMs: e.data.audioMs });
        send.current(text);
        return;
      }
      case "woke":
        voiceTrace.transcribed(null);
        setError(null);
        setPhase({ kind: "woke" });
        return;
      case "ignored":
        voiceTrace.transcribed(null);
        setPhase({ kind: "listening" });
        return;
      case "failed":
        voiceTrace.transcribed(null);
        setError(e.data.code);
        setPhase({ kind: "listening" });
    }
  }, []);

  const stop = useCallback(() => {
    generation.current++;
    setPhase({ kind: "off" });
    void ipc.voiceListenStop().catch(() => undefined);
  }, []);

  const start = useCallback(async () => {
    const gen = ++generation.current;
    setError(null);
    setPhase({ kind: "starting" });
    if (mic.status.kind !== "on" && !(await mic.start())) {
      if (gen === generation.current) setPhase({ kind: "off" }); // the mic shows its own message
      return;
    }
    try {
      await ipc.voiceListenStart(localOnly, (e) => onEvent(gen, e));
      const settings = await ipc.voiceSettings().catch(() => null);
      if (gen !== generation.current) return;
      setWake(settings?.wake ?? false);
      // A turn may already have started while the settings were read.
      setPhase((p) => (p.kind === "starting" ? { kind: "listening" } : p));
    } catch (e) {
      if (gen !== generation.current) return;
      setError(errorCode(e));
      setPhase({ kind: "off" });
    }
  }, [mic, localOnly, onEvent]);

  // The "call HAMZA" key: start listening, or start over (being called needs no wake word).
  const startRef = useRef(start);
  startRef.current = start;
  const kind = useRef(phase.kind);
  kind.current = phase.kind;
  useEffect(
    () =>
      onSummon("handsFree", () => {
        if (kind.current === "off" || kind.current === "listening" || kind.current === "woke") void startRef.current();
      }),
    [],
  );

  // The privacy switch changed while listening: restart under the new rule.
  const on = phase.kind !== "off";

  const previousLocal = useRef(localOnly);
  useEffect(() => {
    if (previousLocal.current === localOnly) return;
    previousLocal.current = localOnly;
    if (on) void start();
  }, [localOnly, on, start]);

  // The mic closed (stopped, failed, or another window took it): listening is over.
  useEffect(() => {
    if (on && phase.kind !== "starting" && mic.status.kind !== "on") {
      generation.current++;
      setPhase({ kind: "off" });
    }
  }, [on, phase.kind, mic.status.kind]);

  // Leaving the Ask page stops listening.
  useEffect(
    () => () => {
      generation.current++;
      void ipc.voiceListenStop().catch(() => undefined);
    },
    [],
  );

  const speaking = speech.status.kind === "playing" || speech.status.kind === "preparing";
  const status =
    phase.kind === "off" || phase.kind === "starting"
      ? null
      : speaking
        ? t("handsFree.paused")
        : wake && phase.kind === "listening"
          ? t("handsFree.listeningWake")
          : t(`handsFree.${phase.kind}`);

  return (
    <span className="talk">
      {error && (
        <span className="talk__msg" role="alert">
          {errorMessage(error)}
        </span>
      )}
      {status && (
        <span className="talk__msg" role="status">
          {status}
        </span>
      )}
      <Button
        type="button"
        variant={on ? "primary" : "ghost"}
        size="sm"
        aria-pressed={on}
        disabled={phase.kind === "starting"}
        onClick={() => (on ? stop() : void start())}
      >
        {t("handsFree.toggle")}
      </Button>
    </span>
  );
}
