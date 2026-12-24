import { useCallback, useEffect, useRef, useState } from "react";
import { errorCode } from "../core";
import { ipc, type ListenEventView } from "../ipc";
import { useMic } from "./mic";
import { useSpeech } from "./speech";
import { voiceTrace } from "./trace";

export type ListenPhase = "off" | "starting" | "listening" | "woke" | "hearing" | "transcribing";

/** The native side reopens a failed mic after 2 s. */
const REOPEN_WAIT_MS = 5_000;

interface Options {
  localOnly: boolean;
  onText: (text: string) => void;
  /** A live conversation: every turn is for HAMZA (no wake phrase) and the mic closes with it. */
  conversation?: boolean;
}

export interface HandsFreeState {
  phase: ListenPhase;
  /** Error code of the last turn or start. */
  error: string | null;
  /** The next turn must start with HAMZA's name. */
  wake: boolean;
  start: () => Promise<void>;
  stop: () => void;
}

/**
 * Hands-free listening: the native side detects the end of each sentence (Silero VAD on the Mac)
 * and sends the turn to the chosen speech-to-text model. Listening stops when the page is left.
 */
export function useHandsFree({ localOnly, onText, conversation = false }: Options): HandsFreeState {
  const mic = useMic();
  const speech = useSpeech();
  const [phase, setPhase] = useState<ListenPhase>("off");
  const [error, setError] = useState<string | null>(null);
  const [wake, setWake] = useState(false);
  const generation = useRef(0);
  const deliver = useRef(onText);
  deliver.current = onText;
  const reading = useRef(speech);
  reading.current = speech;
  const closeMic = useRef(mic.stop);
  closeMic.current = mic.stop;

  const onEvent = useCallback((gen: number, e: ListenEventView) => {
    if (gen !== generation.current) return;
    switch (e.event) {
      case "speech_started": {
        setError(null);
        setPhase("hearing");
        // Speaking interrupts HAMZA, also while the audio is still being made.
        const { status, stop } = reading.current;
        if (status.kind === "playing" || status.kind === "preparing") void stop();
        return;
      }
      case "transcribing":
        voiceTrace.speechEnded();
        setPhase("transcribing");
        return;
      case "transcript": {
        const text = e.data.text.trim();
        setPhase("listening");
        if (!text) {
          voiceTrace.transcribed(null);
          setError("no_speech");
          return;
        }
        voiceTrace.transcribed({ asrMs: e.data.asrMs, audioMs: e.data.audioMs });
        deliver.current(text);
        return;
      }
      case "woke":
        voiceTrace.transcribed(null);
        setError(null);
        setPhase("woke");
        return;
      case "ignored":
        voiceTrace.transcribed(null);
        setPhase("listening");
        return;
      case "failed":
        voiceTrace.transcribed(null);
        setError(e.data.code);
        setPhase("listening");
    }
  }, []);

  const stop = useCallback(() => {
    generation.current++;
    setPhase("off");
    void ipc.voiceListenStop().catch(() => undefined);
    if (conversation) void closeMic.current();
  }, [conversation]);

  const start = useCallback(async () => {
    const gen = ++generation.current;
    setError(null);
    setPhase("starting");
    if (mic.status.kind !== "on" && !(await mic.start())) {
      if (gen === generation.current) setPhase("off"); // the mic shows its own message
      return;
    }
    if (gen !== generation.current) return; // ended while the mic was opening
    try {
      if (conversation) await ipc.voiceListenStart(localOnly, (e) => onEvent(gen, e), true);
      else await ipc.voiceListenStart(localOnly, (e) => onEvent(gen, e));
      const settings = conversation ? null : await ipc.voiceSettings().catch(() => null);
      if (gen !== generation.current) return;
      setWake(settings?.wake ?? false);
      // A turn may already have started while the settings were read.
      setPhase((p) => (p === "starting" ? "listening" : p));
    } catch (e) {
      if (gen !== generation.current) return;
      setError(errorCode(e));
      setPhase("off");
      if (conversation) void closeMic.current();
    }
  }, [mic, localOnly, onEvent, conversation]);

  const on = phase !== "off";

  // The privacy switch changed while listening: restart under the new rule.
  const previousLocal = useRef(localOnly);
  useEffect(() => {
    if (previousLocal.current === localOnly) return;
    previousLocal.current = localOnly;
    if (on) void start();
  }, [localOnly, on, start]);

  // The mic closed: listening is over, on the native side too. After a failure (headphones taken
  // off) the native side tries once to reopen it, so wait for that first.
  const micKind = mic.status.kind;
  const active = on && phase !== "starting";
  const lost = useRef(false);
  const restart = useRef(start);
  restart.current = start;
  useEffect(() => {
    if (!active) {
      lost.current = false;
      return;
    }
    if (micKind === "on") {
      // Reopened: a live conversation goes on without a wake phrase.
      if (lost.current && conversation) void restart.current();
      lost.current = false;
      return;
    }
    const end = () => {
      generation.current++;
      setPhase("off");
      void ipc.voiceListenStop().catch(() => undefined);
    };
    if (micKind !== "error") {
      end();
      return;
    }
    lost.current = true;
    const timer = window.setTimeout(end, REOPEN_WAIT_MS);
    return () => window.clearTimeout(timer);
  }, [active, micKind, conversation]);

  // Leaving the page stops listening.
  useEffect(
    () => () => {
      generation.current++;
      void ipc.voiceListenStop().catch(() => undefined);
      if (conversation) void closeMic.current();
    },
    [conversation],
  );

  return { phase, error, wake, start, stop };
}
