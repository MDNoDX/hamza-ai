import { describe, expect, it } from "vitest";
import { askReducer, emptyAsk, type AskState } from "../ask/run";
import { deriveOrbState, ORB_STATES, ORB_TARGETS, orbFrameRate } from "./orbState";
import { uz, en } from "../i18n";

const sent: AskState = askReducer(emptyAsk, { type: "send", runId: "r1", userId: "u1", assistantId: "a1", text: "Salom" });

describe("deriveOrbState", () => {
  it("is idle with no run and thinking right after sending", () => {
    expect(deriveOrbState(emptyAsk)).toBe("idle");
    expect(deriveOrbState(sent)).toBe("thinking");
  });

  it("follows real run state: tools, pause, streamed text, errors", () => {
    const tool: AskState = { ...sent, run: { ...sent.run, tools: [{ callId: "c", tool: "system_time", state: "running", errorCode: null }] } };
    expect(deriveOrbState(tool)).toBe("executing");
    expect(deriveOrbState({ ...sent, run: { ...sent.run, paused: true } })).toBe("sleep");
    const streaming: AskState = {
      ...sent,
      conversation: { messages: sent.conversation.messages.map((m) => (m.id === "a1" ? { ...m, text: "Va" } : m)) },
    };
    expect(deriveOrbState(streaming)).toBe("speaking");
    const failed = askReducer(sent, { type: "failed", runId: "r1", code: "network", message: "" });
    expect(deriveOrbState(failed)).toBe("error");
  });

  it("never claims to listen (no mic pipeline yet)", () => {
    const seen = new Set([emptyAsk, sent].map(deriveOrbState));
    expect(seen.has("listening")).toBe(false);
  });

  it("has targets, a frame rate and uz/en labels for every state", () => {
    for (const s of ORB_STATES) {
      expect(ORB_TARGETS[s]).toBeDefined();
      expect(orbFrameRate(s)).toBeTruthy();
      expect(uz.orb.state[s]).toBeTruthy();
      expect(en.orb.state[s]).toBeTruthy();
    }
  });
});
