import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { ipc, type MicEventView } from "../ipc";
import { orbAudio, SILENT } from "../orb/orbState";

/**
 * The microphone as the UI sees it. The native side owns the device; the UI only gets levels.
 * Kept above the router so the mic does not close when the page changes.
 */
export type MicStatus =
  | { kind: "off" }
  | { kind: "starting" }
  | { kind: "on"; device: string; silentInput: boolean }
  | { kind: "error"; code: string };

export interface Mic {
  status: MicStatus;
  /** Resolves true when the mic is open. */
  start: () => Promise<boolean>;
  stop: () => Promise<void>;
}

const MicContext = createContext<Mic | null>(null);

function codeOf(e: unknown): string {
  return typeof e === "object" && e !== null && "code" in e && typeof e.code === "string" ? e.code : "unknown";
}

export function MicProvider({ children }: { children: ReactNode }) {
  const [status, setStatus] = useState<MicStatus>({ kind: "off" });
  const generation = useRef(0);

  const onEvent = useCallback((gen: number, event: MicEventView) => {
    if (gen !== generation.current) return; // a stale stream after stop/restart
    if (event.event === "level") {
      const { level, low, mid, high, silentInput } = event.data;
      orbAudio.current = { level, low, mid, high };
      setStatus((s) => (s.kind === "on" && s.silentInput !== silentInput ? { ...s, silentInput } : s));
    } else if (event.event === "resumed") {
      // Reopened by the native side after sleep or a device change.
      setStatus({ kind: "on", device: event.data.device, silentInput: false });
    } else {
      orbAudio.current = { ...SILENT };
      setStatus({ kind: "error", code: event.data.code });
    }
  }, []);

  const start = useCallback(async () => {
    const gen = ++generation.current;
    setStatus({ kind: "starting" });
    try {
      const info = await ipc.micStart((e) => onEvent(gen, e));
      if (gen !== generation.current) return false;
      setStatus({ kind: "on", device: info.device, silentInput: false });
      return true;
    } catch (e) {
      if (gen === generation.current) setStatus({ kind: "error", code: codeOf(e) });
      return false;
    }
  }, [onEvent]);

  const stop = useCallback(async () => {
    generation.current++;
    orbAudio.current = { ...SILENT };
    setStatus({ kind: "off" });
    try {
      await ipc.micStop();
    } catch {
      // Already closed on the native side; the UI is off either way.
    }
  }, []);

  // Close the device if the provider goes away (window reload).
  useEffect(
    () => () => {
      generation.current++;
      orbAudio.current = { ...SILENT };
      void ipc.micStop().catch(() => undefined);
    },
    [],
  );

  return <MicContext.Provider value={{ status, start, stop }}>{children}</MicContext.Provider>;
}

export function useMic(): Mic {
  const m = useContext(MicContext);
  if (!m) throw new Error("useMic needs <MicProvider>");
  return m;
}
