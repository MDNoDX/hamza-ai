import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { errorCode } from "../core";
import { ipc, type SpeechEventView } from "../ipc";
import { orbAudio, SILENT } from "../orb/orbState";
import { nextChunk } from "./streamRead";
import { voiceTrace } from "./trace";

/**
 * Read-aloud. The native side generates and plays the audio; the UI gets playback levels (for
 * the orb) and the end. Kept above the router so a reading continues across pages.
 */
export type SpeechStatus =
  | { kind: "idle" }
  | { kind: "preparing"; messageId: string }
  | { kind: "playing"; messageId: string }
  | { kind: "error"; code: string };

export interface Speech {
  status: SpeechStatus;
  speak: (messageId: string, text: string, localOnly: boolean) => Promise<void>;
  stop: () => Promise<void>;
  autoRead: boolean;
  setAutoRead: (v: boolean) => void;
  /**
   * Follow a reply as it streams: start reading at the first sentences, append the rest as it
   * arrives. `phase` "complete" sends the rest (or reads the whole reply if nothing started);
   * "ended" (error / cancel) stops taking text.
   */
  follow: (messageId: string, text: string, localOnly: boolean, phase: "streaming" | "complete" | "ended") => void;
}

interface Follow {
  messageId: string;
  sent: number;
  started: boolean;
  closed: boolean;
  /** Reading generation when it started; a stop or another reading ends the follow. */
  gen: number;
}

const SpeechContext = createContext<Speech | null>(null);
const AUTO_READ_KEY = "hamza.autoRead";

export function SpeechProvider({ children }: { children: ReactNode }) {
  const [status, setStatus] = useState<SpeechStatus>({ kind: "idle" });
  const [autoRead, setAutoReadState] = useState(() => {
    try {
      return window.localStorage.getItem(AUTO_READ_KEY) === "1";
    } catch {
      return false;
    }
  });
  const generation = useRef(0);

  const setAutoRead = useCallback((v: boolean) => {
    setAutoReadState(v);
    try {
      window.localStorage.setItem(AUTO_READ_KEY, v ? "1" : "0");
    } catch {
      // Storage unavailable: the choice lasts for this session only.
    }
  }, []);

  const onEvent = useCallback((gen: number, event: SpeechEventView) => {
    if (gen !== generation.current) return;
    if (event.event === "level") {
      voiceTrace.playbackStarted();
      orbAudio.current = { ...event.data };
      return;
    }
    orbAudio.current = { ...SILENT };
    setStatus(event.event === "failed" ? { kind: "error", code: event.data.code } : { kind: "idle" });
  }, []);

  const speak = useCallback(
    async (messageId: string, text: string, localOnly: boolean, open = false) => {
      const gen = ++generation.current;
      setStatus({ kind: "preparing", messageId });
      voiceTrace.ttsRequested();
      try {
        const r = open
          ? await ipc.voiceSpeak(text, localOnly, (e) => onEvent(gen, e), true)
          : await ipc.voiceSpeak(text, localOnly, (e) => onEvent(gen, e));
        voiceTrace.ttsReady(r.ttsMs);
        // Playback may already have ended (very short audio); only move forward from "preparing".
        if (gen === generation.current) setStatus((s) => (s.kind === "preparing" ? { kind: "playing", messageId } : s));
      } catch (e) {
        voiceTrace.replyNotSpoken();
        if (gen === generation.current) setStatus({ kind: "error", code: errorCode(e) });
      }
    },
    [onEvent],
  );

  const followed = useRef<Follow | null>(null);
  const follow = useCallback(
    (messageId: string, text: string, localOnly: boolean, phase: "streaming" | "complete" | "ended") => {
      let f = followed.current;
      if (!f || f.messageId !== messageId) {
        f = { messageId, sent: 0, started: false, closed: false, gen: -1 };
        followed.current = f;
      }
      if (f.closed) return;
      if (f.started && f.gen !== generation.current) {
        f.closed = true; // stopped or replaced by the user
        return;
      }
      if (phase === "ended") {
        f.closed = true;
        if (f.started) void ipc.voiceSpeakAppend("", true).catch(() => undefined);
        return;
      }
      if (phase === "complete") {
        f.closed = true;
        if (!f.started) void speak(messageId, text, localOnly);
        else void ipc.voiceSpeakAppend(text.slice(f.sent), true).catch(() => undefined);
        return;
      }
      const step = nextChunk(text, f.sent, f.started);
      if (step.kind === "wait") return;
      f.sent = step.sent;
      if (step.kind === "start") {
        f.started = true;
        f.gen = generation.current + 1; // the generation `speak` is about to take
        void speak(messageId, step.text, localOnly, true);
      } else {
        void ipc.voiceSpeakAppend(step.text, false).catch(() => undefined);
      }
    },
    [speak],
  );

  const stop = useCallback(async () => {
    generation.current++;
    orbAudio.current = { ...SILENT };
    setStatus({ kind: "idle" });
    try {
      await ipc.voiceSpeakStop();
    } catch {
      // Nothing was playing on the native side.
    }
  }, []);

  useEffect(
    () => () => {
      generation.current++;
      void ipc.voiceSpeakStop().catch(() => undefined);
    },
    [],
  );

  return (
    <SpeechContext.Provider value={{ status, speak, stop, autoRead, setAutoRead, follow }}>
      {children}
    </SpeechContext.Provider>
  );
}

export function useSpeech(): Speech {
  const s = useContext(SpeechContext);
  if (!s) throw new Error("useSpeech needs <SpeechProvider>");
  return s;
}
