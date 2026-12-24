import { describe, expect, it } from "vitest";
import { conversationReducer as reduce, emptyConversation, isStreaming, type ConversationEvent } from "./conversation";

function run(events: ConversationEvent[]) {
  return events.reduce(reduce, emptyConversation);
}

describe("conversationReducer", () => {
  it("starts empty", () => {
    expect(emptyConversation.messages).toEqual([]);
  });

  it("adds trimmed user messages and ignores blank ones", () => {
    const s = run([
      { type: "user", id: "u1", text: "  hello  " },
      { type: "user", id: "u2", text: "   " },
    ]);
    expect(s.messages).toEqual([{ id: "u1", role: "user", text: "hello", status: "complete" }]);
  });

  it("a run that goes on after an instruction answers in a new bubble; an empty one is dropped", () => {
    const base: ConversationEvent[] = [
      { type: "assistant-start", id: "a1" },
      { type: "user", id: "u2", text: "davomi" },
    ];
    expect(run([...base, { type: "assistant-next", id: "a1" }]).messages.map((m) => m.id)).toEqual(["u2"]);
    const kept = run([base[0]!, { type: "assistant-delta", id: "a1", text: "Ha" }, base[1]!, { type: "assistant-next", id: "a1" }]);
    expect(kept.messages[0]).toMatchObject({ id: "a1", text: "Ha", status: "complete" });
  });

  it("streams assistant deltas into one message and completes it", () => {
    const s = run([
      { type: "user", id: "u1", text: "hi" },
      { type: "assistant-start", id: "a1" },
      { type: "assistant-delta", id: "a1", text: "Hel" },
      { type: "assistant-delta", id: "a1", text: "lo" },
    ]);
    expect(isStreaming(s)).toBe(true);
    expect(s.messages[1]).toMatchObject({ role: "assistant", text: "Hello", status: "streaming" });
    const done = reduce(s, { type: "assistant-done", id: "a1" });
    expect(isStreaming(done)).toBe(false);
    expect(done.messages[1]?.status).toBe("complete");
  });

  it("never changes a finished message", () => {
    const done = run([
      { type: "assistant-start", id: "a1" },
      { type: "assistant-delta", id: "a1", text: "ok" },
      { type: "assistant-done", id: "a1" },
    ]);
    expect(reduce(done, { type: "assistant-delta", id: "a1", text: "!" })).toBe(done);
    expect(reduce(done, { type: "assistant-error", id: "a1", message: "x" })).toBe(done);
  });

  it("records errors and cancellation", () => {
    const err = run([
      { type: "assistant-start", id: "a1" },
      { type: "assistant-error", id: "a1", message: "rate limited" },
    ]);
    expect(err.messages[0]).toMatchObject({ status: "error", error: "rate limited" });
    const cancelled = run([
      { type: "assistant-start", id: "a2" },
      { type: "assistant-cancel", id: "a2" },
    ]);
    expect(cancelled.messages[0]?.status).toBe("cancelled");
  });

  it("ignores duplicate ids and events for unknown messages", () => {
    const s = run([{ type: "assistant-start", id: "a1" }]);
    expect(reduce(s, { type: "assistant-start", id: "a1" })).toBe(s);
    expect(reduce(s, { type: "assistant-delta", id: "zz", text: "x" })).toBe(s);
  });
});
