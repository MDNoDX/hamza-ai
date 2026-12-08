import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { errorCode } from "../core";
import { ipc, type SpeechEventView } from "../ipc";
import { orbAudio, SILENT } from "../orb/orbState";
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
    async (messageId: string, text: string, localOnly: boolean) => {
      const gen = ++generation.current;
      setStatus({ kind: "preparing", messageId });
      voiceTrace.ttsRequested();
      try {
        const r = await ipc.voiceSpeak(text, localOnly, (e) => onEvent(gen, e));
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
    <SpeechContext.Provider value={{ status, speak, stop, autoRead, setAutoRead }}>{children}</SpeechContext.Provider>
  );
}

export function useSpeech(): Speech {
  const s = useContext(SpeechContext);
  if (!s) throw new Error("useSpeech needs <SpeechProvider>");
  return s;
}
