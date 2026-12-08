import { beforeEach, describe, expect, it } from "vitest";
import { VoiceTraceStore } from "./trace";

function store() {
  let now = 0;
  const s = new VoiceTraceStore(() => now);
  return { s, at: (t: number) => (now = t) };
}

describe("voice trace", () => {
  beforeEach(() => window.localStorage.clear());

  it("records every stage of a spoken round trip relative to the end of speech", () => {
    const { s, at } = store();
    at(1000);
    s.speechEnded();
    at(1700);
    s.transcribed({ asrMs: 650, audioMs: 1500 });
    at(1710);
    s.sent("r1");
    s.chatEvent("other", { event: "text_delta", data: { text: "x" } });
    at(2100);
    s.chatEvent("r1", { event: "text_delta", data: { text: "Salom" } });
    at(2500);
    s.chatEvent("r1", { event: "text_delta", data: { text: "!" } });
    at(3000);
    s.chatEvent("r1", { event: "done", data: { stopReason: "end_turn" } });
    at(3010);
    s.ttsRequested();
    at(3800);
    s.ttsReady(760);
    at(3850);
    s.playbackStarted();
    const [turn] = s.snapshot();
    expect(turn?.outcome).toBe("complete");
    expect(turn?.stages).toEqual({
      speechEnd: 0,
      asrFinal: 700,
      sent: 710,
      firstToken: 1100,
      replyDone: 2000,
      ttsRequest: 2010,
      ttsReady: 2800,
      playbackStart: 2850,
    });
    expect(turn?.asrModelMs).toBe(650);
    expect(turn?.ttsModelMs).toBe(760);
  });

  it("ends as text-only when the reply is not read, and drops failed or unsent turns", () => {
    const { s, at } = store();
    s.speechEnded();
    s.transcribed({ asrMs: 1, audioMs: 1 });
    s.sent("r1");
    s.chatEvent("r1", { event: "done", data: { stopReason: "end_turn" } });
    s.replyNotSpoken();
    expect(s.snapshot()[0]?.outcome).toBe("text_only");

    s.speechEnded();
    s.transcribed(null);
    expect(s.snapshot()[0]?.outcome).toBe("abandoned");

    at(0);
    s.speechEnded();
    s.transcribed({ asrMs: 1, audioMs: 1 });
    at(200_000); // sent long after dictation: typed follow-up, not a voice round trip
    s.sent("r2");
    expect(s.snapshot()[0]?.outcome).toBe("abandoned");
    expect(s.snapshot()[0]?.stages.sent).toBeUndefined();
  });

  it("a manual read of an old reply does not open or change a turn", () => {
    const { s } = store();
    s.ttsRequested();
    s.playbackStarted();
    expect(s.snapshot()).toEqual([]);
  });
});
