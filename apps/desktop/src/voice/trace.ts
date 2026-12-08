import { useSyncExternalStore } from "react";
import type { ChatEventView } from "../ipc";

/**
 * Per-turn voice latency trace (VOICE_AND_ORB_DESIGN.md §A2). Times are `performance.now()` in
 * the UI, so they measure what the user experiences, including IPC. Stages a turn did not reach
 * stay absent; nothing is estimated.
 */
export type TraceStage =
  | "speechEnd"
  | "asrFinal"
  | "sent"
  | "firstToken"
  | "replyDone"
  | "ttsRequest"
  | "ttsReady"
  | "playbackStart";

export interface VoiceTurn {
  id: number;
  /** Wall-clock start, for display only. */
  startedAt: number;
  /** Milliseconds from `speechEnd` to each stage reached. */
  stages: Partial<Record<TraceStage, number>>;
  /** Core-measured model times, when the core reported them. */
  asrModelMs?: number;
  ttsModelMs?: number;
  /** Audio length sent to speech-to-text. */
  audioMs?: number;
  /** How the turn ended: complete, no reply read aloud, or dropped. */
  outcome: "open" | "complete" | "text_only" | "abandoned";
}

const MAX_TURNS = 20;
/** A dictated turn that is not sent within this time is not a voice round trip. */
const SEND_WINDOW_MS = 120_000;
const STORAGE_KEY = "hamza.voiceTrace";

type Listener = () => void;

class VoiceTraceStore {
  private turns: VoiceTurn[] = [];
  private open: { turn: VoiceTurn; t0: number; runId?: string } | null = null;
  private listeners = new Set<Listener>();
  private nextId = 1;
  private now: () => number;

  constructor(now: () => number = () => performance.now()) {
    this.now = now;
    try {
      const saved = JSON.parse(window.localStorage.getItem(STORAGE_KEY) ?? "[]") as unknown;
      if (Array.isArray(saved)) this.turns = (saved as VoiceTurn[]).slice(0, MAX_TURNS);
      this.nextId = (this.turns[0]?.id ?? 0) + 1;
    } catch {
      this.turns = [];
    }
  }

  subscribe = (l: Listener) => {
    this.listeners.add(l);
    return () => this.listeners.delete(l);
  };
  snapshot = () => this.turns;

  private emit() {
    this.turns = [...this.turns];
    try {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(this.turns.filter((t) => t.outcome !== "open")));
    } catch {
      // Storage unavailable: traces last for this session only.
    }
    for (const l of this.listeners) l();
  }

  private mark(stage: TraceStage) {
    if (!this.open || this.open.turn.stages[stage] !== undefined) return;
    this.open.turn.stages = { ...this.open.turn.stages, [stage]: Math.round(this.now() - this.open.t0) };
    this.emit();
  }

  private finish(outcome: VoiceTurn["outcome"]) {
    if (!this.open) return;
    this.open.turn.outcome = outcome;
    this.open = null;
    this.emit();
  }

  /** Push-to-talk released: a new turn starts at the end of speech. */
  speechEnded() {
    if (this.open) this.finish("abandoned");
    const turn: VoiceTurn = { id: this.nextId++, startedAt: Date.now(), stages: { speechEnd: 0 }, outcome: "open" };
    this.open = { turn, t0: this.now() };
    this.turns = [turn, ...this.turns].slice(0, MAX_TURNS);
    this.emit();
  }

  transcribed(r: { asrMs: number; audioMs: number } | null) {
    if (!this.open) return;
    if (r === null) {
      this.finish("abandoned");
      return;
    }
    this.open.turn.asrModelMs = r.asrMs;
    this.open.turn.audioMs = r.audioMs;
    this.mark("asrFinal");
  }

  /** A chat run started; it belongs to the open turn if the dictation was just sent. */
  sent(runId: string) {
    const o = this.open;
    if (!o || o.runId !== undefined || o.turn.stages.asrFinal === undefined) return;
    if (this.now() - o.t0 > SEND_WINDOW_MS) {
      this.finish("abandoned");
      return;
    }
    o.runId = runId;
    this.mark("sent");
  }

  chatEvent(runId: string, event: ChatEventView) {
    if (!this.open || this.open.runId !== runId) return;
    if (event.event === "text_delta") this.mark("firstToken");
    if (event.event === "done" || event.event === "error") {
      this.mark("replyDone");
      if (event.event === "error") this.finish("abandoned");
    }
  }

  runFailed(runId: string) {
    if (this.open?.runId === runId) this.finish("abandoned");
  }

  /** Read-aloud of the reply was requested; a turn waiting for it continues. */
  ttsRequested() {
    if (this.open?.turn.stages.replyDone !== undefined) this.mark("ttsRequest");
  }

  ttsReady(ttsModelMs: number) {
    if (this.open?.turn.stages.ttsRequest === undefined) return;
    this.open.turn.ttsModelMs = ttsModelMs;
    this.mark("ttsReady");
  }

  playbackStarted() {
    if (this.open?.turn.stages.ttsRequest === undefined) return;
    this.mark("playbackStart");
    this.finish("complete");
  }

  /** The reply finished and will not be read aloud (or reading failed). */
  replyNotSpoken() {
    if (this.open?.turn.stages.replyDone !== undefined) this.finish("text_only");
  }

  /** Forget all turns, including one in progress. */
  clear() {
    this.open = null;
    this.turns = [];
    this.emit();
  }
}

export const voiceTrace = new VoiceTraceStore();

export function useVoiceTurns(): VoiceTurn[] {
  return useSyncExternalStore(voiceTrace.subscribe, voiceTrace.snapshot);
}

/** Exposed for tests. */
export { VoiceTraceStore };
