import { createContext, useContext, useReducer, useRef, useState, type Dispatch, type MutableRefObject, type ReactNode } from "react";
import type { ModelRefView } from "@hamza/ipc-types";
import { askReducer, emptyAsk, type AskAction, type AskState } from "./run";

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
}

const AskSessionContext = createContext<AskSession | null>(null);

export function AskSessionProvider({ children }: { children: ReactNode }) {
  const [ask, dispatch] = useReducer(askReducer, emptyAsk);
  const conversationId = useRef(newId("conv"));
  const [localOnly, setLocalOnly] = useState(false);
  const [model, setModel] = useState<ModelRefView | null>(null);
  return (
    <AskSessionContext.Provider value={{ ask, dispatch, conversationId, localOnly, setLocalOnly, model, setModel }}>
      {children}
    </AskSessionContext.Provider>
  );
}

export function useAskSession(): AskSession {
  const s = useContext(AskSessionContext);
  if (!s) throw new Error("useAskSession needs <AskSessionProvider>");
  return s;
}
