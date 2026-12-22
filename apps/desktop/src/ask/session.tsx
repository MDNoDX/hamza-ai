import { createContext, useContext, useEffect, useReducer, useRef, useState, type Dispatch, type MutableRefObject, type ReactNode } from "react";
import type { ModelRefView } from "@hamza/ipc-types";
import { ipc, isTauri } from "../ipc";
import { askReducer, emptyAsk, isRunning, type AskAction, type AskState } from "./run";

export function newId(prefix: string): string {
  const raw =
    typeof crypto !== "undefined" && "randomUUID" in crypto
      ? crypto.randomUUID()
      : `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;
  return `${prefix}-${raw}`;
}

/** The Ask conversation, kept above the router so leaving the page does not lose it (K19). */
export interface AskSession {
  ask: AskState;
  dispatch: Dispatch<AskAction>;
  conversationId: MutableRefObject<string>;
  localOnly: boolean;
  setLocalOnly: (v: boolean) => void;
  model: ModelRefView | null;
  setModel: (m: ModelRefView | null) => void;
  /** False until a reopened window has its privacy choice back: nothing may be sent before. */
  restored: boolean;
}

/** What a reopened window gets back; the core keeps it in memory only (the window is released when idle). */
export interface SavedSession {
  conversationId: string;
  conversation: AskState["conversation"];
  lastModel: AskState["lastModel"];
  localOnly: boolean;
  model: ModelRefView | null;
}

/** Above this only the choices are kept, not the messages (the core refuses more than 4 MB). */
const MAX_SAVED_CHARS = 1_000_000;

export function serializeSession(saved: SavedSession): string {
  const json = JSON.stringify(saved);
  return json.length <= MAX_SAVED_CHARS ? json : JSON.stringify({ ...saved, conversation: emptyAsk.conversation });
}

const AskSessionContext = createContext<AskSession | null>(null);

export function AskSessionProvider({ children }: { children: ReactNode }) {
  const [ask, dispatch] = useReducer(askReducer, emptyAsk);
  const conversationId = useRef(newId("conv"));
  const [localOnly, setLocalOnly] = useState(false);
  const [model, setModel] = useState<ModelRefView | null>(null);
  const [restored, setRestored] = useState(!isTauri());
  const running = isRunning(ask);
  useEffect(() => {
    if (!isTauri()) return;
    let cancelled = false;
    void ipc
      .uiSessionLoad()
      .then((json) => {
        if (cancelled || !json) return;
        const saved = JSON.parse(json) as SavedSession;
        if (saved.conversation.messages.length > 0) {
          conversationId.current = saved.conversationId;
        } else {
          // No messages to show (none yet, or too long to keep): the core must not go on sending a
          // history the owner cannot see. The new window keeps its own fresh id.
          void ipc.chatReset(saved.conversationId).catch(() => undefined);
        }
        setLocalOnly(saved.localOnly);
        setModel(saved.model);
        dispatch({ type: "restore", conversation: saved.conversation, lastModel: saved.lastModel });
      })
      // The choice is unknown: take the private one; the owner sees it and can change it.
      .catch(() => {
        if (!cancelled) setLocalOnly(true);
      })
      .finally(() => {
        if (!cancelled) setRestored(true);
      });
    return () => {
      cancelled = true;
    };
  }, []);
  useEffect(() => {
    if (!isTauri() || !restored || running) return;
    const saved: SavedSession = {
      conversationId: conversationId.current,
      conversation: ask.conversation,
      lastModel: ask.lastModel,
      localOnly,
      model,
    };
    void ipc.uiSessionSave(serializeSession(saved)).catch(() => undefined);
  }, [restored, running, ask.conversation, ask.lastModel, localOnly, model]);
  return (
    <AskSessionContext.Provider value={{ ask, dispatch, conversationId, localOnly, setLocalOnly, model, setModel, restored }}>
      {children}
    </AskSessionContext.Provider>
  );
}

export function useAskSession(): AskSession {
  const s = useContext(AskSessionContext);
  if (!s) throw new Error("useAskSession needs <AskSessionProvider>");
  return s;
}
