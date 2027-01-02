import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { ipc, isTauri, type AppInfo, type AuditSummary, type CapabilityView } from "./ipc";

export type CoreState =
  | { kind: "loading" }
  | { kind: "not-connected" }
  | { kind: "error"; code: string; message: string }
  | { kind: "ready"; info: AppInfo; capabilities: CapabilityView[]; audit: AuditSummary };

/** `IpcError.code` of a failed command; anything else is "unknown". */
export function errorCode(error: unknown): string {
  if (typeof error === "object" && error !== null && "code" in error) {
    const code = (error as { code: unknown }).code;
    if (typeof code === "string" && code.length > 0) return code;
  }
  return "unknown";
}

export async function loadCore(): Promise<CoreState> {
  if (!isTauri()) return { kind: "not-connected" };
  try {
    const [info, capabilities, audit] = await Promise.all([
      ipc.appInfo(),
      ipc.capabilities(),
      ipc.auditSummary(),
    ]);
    return { kind: "ready", info, capabilities, audit };
  } catch (error) {
    return { kind: "error", code: errorCode(error), message: error instanceof Error ? error.message : String(error) };
  }
}

/** Where a connected chat model runs, from the registry only. */
export type ModelPlace = "none" | "local" | "cloud" | "both";

export function modelPlace(state: CoreState): ModelPlace {
  if (state.kind !== "ready") return "none";
  const on = (id: string) => state.capabilities.some((c) => c.id === id && c.status.status === "available");
  const local = on("chat.local");
  const cloud = on("chat.cloud");
  return local && cloud ? "both" : local ? "local" : cloud ? "cloud" : "none";
}

/** True when the registry says at least one chat capability is Available. */
export function chatAvailable(state: CoreState): boolean {
  return modelPlace(state) !== "none";
}

interface CoreContextValue {
  state: CoreState;
  /** Reads the snapshot again and shows that it is loading. */
  reload: () => void;
  /** Reads it again in place: the page stays as it is until the new snapshot is here. */
  refresh: () => Promise<void>;
}

const CoreContext = createContext<CoreContextValue | null>(null);

/** Loads the read-only core snapshot and shares it with every page. */
export function CoreProvider({ children }: { children: ReactNode }) {
  const [state, setState] = useState<CoreState>({ kind: "loading" });
  const latest = useRef(0);

  const refresh = useCallback(async () => {
    const mine = ++latest.current;
    const next = await loadCore();
    if (mine !== latest.current) return; // a newer read is on its way
    // One failed background read does not take away what is already on the screen.
    setState((current) => (current.kind === "ready" && next.kind !== "ready" ? current : next));
  }, []);

  useEffect(() => {
    void refresh();
    return () => {
      latest.current++;
    };
  }, [refresh]);

  const reload = useCallback(() => {
    setState({ kind: "loading" });
    void refresh();
  }, [refresh]);

  // Back from installing Ollama, a model or making a key: look again, until something can answer.
  const waiting = state.kind === "error" || (state.kind === "ready" && !chatAvailable(state));
  useEffect(() => {
    if (!waiting) return;
    const look = () => void refresh();
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, [waiting, refresh]);

  return <CoreContext.Provider value={{ state, reload, refresh }}>{children}</CoreContext.Provider>;
}

export function useCore(): CoreContextValue {
  const value = useContext(CoreContext);
  if (!value) throw new Error("useCore must be used inside <CoreProvider>");
  return value;
}

/** For shared parts that are also rendered without a core: nothing to call there. */
export function useCoreActions(): Partial<Pick<CoreContextValue, "reload" | "refresh">> {
  return useContext(CoreContext) ?? {};
}

/**
 * Registry entries for the given ids, in the given order. Ids the registry does not know are
 * returned as `unknown` so the UI can say so instead of guessing a status.
 */
export function pickCapabilities(
  all: readonly CapabilityView[],
  ids: readonly string[],
): { found: CapabilityView[]; unknown: string[] } {
  const byId = new Map(all.map((c) => [c.id, c]));
  const found: CapabilityView[] = [];
  const unknown: string[] = [];
  for (const id of ids) {
    const cap = byId.get(id);
    if (cap) found.push(cap);
    else unknown.push(id);
  }
  return { found, unknown };
}
