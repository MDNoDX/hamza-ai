import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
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

interface CoreContextValue {
  state: CoreState;
  reload: () => void;
}

const CoreContext = createContext<CoreContextValue | null>(null);

/** Loads the read-only core snapshot once and shares it with every page. */
export function CoreProvider({ children }: { children: ReactNode }) {
  const [state, setState] = useState<CoreState>({ kind: "loading" });
  const [reloadKey, setReloadKey] = useState(0);

  useEffect(() => {
    let cancelled = false;
    void loadCore().then((next) => {
      if (!cancelled) setState(next);
    });
    return () => {
      cancelled = true;
    };
  }, [reloadKey]);

  const reload = useCallback(() => {
    setState({ kind: "loading" });
    setReloadKey((k) => k + 1);
  }, []);

  return <CoreContext.Provider value={{ state, reload }}>{children}</CoreContext.Provider>;
}

export function useCore(): CoreContextValue {
  const value = useContext(CoreContext);
  if (!value) throw new Error("useCore must be used inside <CoreProvider>");
  return value;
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
