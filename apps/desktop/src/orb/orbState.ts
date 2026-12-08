/**
 * Orb state, derived only from real Ask run state (VOICE_AND_ORB_DESIGN §B3).
 * LISTENING needs the native mic pipeline (not built yet), so it is never produced here.
 * Until TTS exists, SPEAKING follows the streamed reply text, the real output signal.
 */
import type { AskState } from "../ask/run";

export type OrbState = "idle" | "listening" | "thinking" | "speaking" | "executing" | "error" | "sleep";

export const ORB_STATES: readonly OrbState[] = ["idle", "listening", "thinking", "speaking", "executing", "error", "sleep"];

export function deriveOrbState(ask: AskState): OrbState {
  const { run } = ask;
  const messages = ask.conversation.messages;
  if (run.runId !== null) {
    if (run.paused) return "sleep";
    if (run.approvals.length > 0) return "executing";
    if (run.tools.some((t) => t.state === "running" || t.state === "proposed")) return "executing";
    const streaming = messages.find((m) => m.id === run.assistantId);
    if (streaming && streaming.text.length > 0) return "speaking";
    return "thinking";
  }
  const last = messages[messages.length - 1];
  if (last && last.role === "assistant" && last.status === "error") return "error";
  return "idle";
}

/** Visual targets per state; the scene eases toward them (no hard cuts). */
export interface OrbTargets {
  /** Overall energy: displacement amplitude and particle speed. */
  energy: number;
  /** Flow speed multiplier. */
  speed: number;
  /** Core brightness. */
  glow: number;
  /** Scale offset from 1. */
  scale: number;
  /** 0 cyan → 1 violet (executing). */
  violet: number;
  /** 0 → 1 amber rim (error). */
  amber: number;
  /** Core pulse frequency in Hz (0 = breathing only). */
  pulse: number;
}

export const ORB_TARGETS: Record<OrbState, OrbTargets> = {
  idle: { energy: 0.25, speed: 0.35, glow: 0.75, scale: 0, violet: 0, amber: 0, pulse: 0 },
  listening: { energy: 0.6, speed: 0.6, glow: 1.0, scale: 0.04, violet: 0, amber: 0, pulse: 0 },
  thinking: { energy: 0.7, speed: 1.1, glow: 0.95, scale: 0.02, violet: 0.15, amber: 0, pulse: 1.2 },
  speaking: { energy: 0.85, speed: 0.9, glow: 1.15, scale: 0.035, violet: 0, amber: 0, pulse: 0 },
  executing: { energy: 0.8, speed: 1.4, glow: 1.0, scale: 0.025, violet: 1, amber: 0, pulse: 0.8 },
  error: { energy: 0.2, speed: 0.25, glow: 0.55, scale: -0.02, violet: 0, amber: 1, pulse: 0 },
  sleep: { energy: 0.08, speed: 0.12, glow: 0.35, scale: -0.03, violet: 0, amber: 0, pulse: 0 },
};

/** Active states render every frame; calm ones render at a low rate. */
export function orbFrameRate(state: OrbState): "full" | number {
  if (state === "idle" || state === "error") return 20;
  if (state === "sleep") return 8;
  return "full";
}
