import { describe, expect, it } from "vitest";
import { nextChunk, speakableEnd } from "./streamRead";

describe("streaming read-aloud chunks", () => {
  it("ends prefixes at sentence ends and line breaks, never inside code", () => {
    expect(speakableEnd("Salom")).toBe(0);
    expect(speakableEnd("Salom. Qalay")).toBe(6);
    expect(speakableEnd("v1.2 chiqdi")).toBe(0);
    expect(speakableEnd("Ha!\nYoʻq")).toBe(4);
    expect(speakableEnd("Mana:\n```\nlet a = 1. b\n")).toBe(6);
    expect(speakableEnd("Mana:\n```\nx\n```\nTayyor. ")).toBe(23);
  });

  it("waits for a long enough first chunk, then appends each new sentence", () => {
    expect(nextChunk("Ha. Yoʻq", 0, false)).toEqual({ kind: "wait" });
    const t = "Bu birinchi gap, u qirq belgidan uzunroq boʻladi. Ikkinchi";
    const first = "Bu birinchi gap, u qirq belgidan uzunroq boʻladi.";
    const sent = first.length;
    expect(nextChunk(t, 0, false)).toEqual({ kind: "start", text: first, sent });
    expect(nextChunk(t, sent, true)).toEqual({ kind: "wait" });
    const more = t + " gap. Uch";
    expect(nextChunk(more, sent, true)).toEqual({ kind: "append", text: " Ikkinchi gap.", sent: more.indexOf(" Uch") });
  });
});
