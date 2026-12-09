/**
 * Reading a reply aloud while it streams: which prefix of the text is ready to be spoken.
 * A prefix ends after a sentence end (". ", "! ", "? ", "… ") or a line break, never inside an
 * open code block (code is not read aloud, and a half block would be read as text).
 */
export const FIRST_CHUNK_CHARS = 40;

/** Index just after the last sentence end in `text` that is outside a code block, or 0. */
export function speakableEnd(text: string): number {
  let end = 0;
  let inCode = false;
  for (let i = 0; i < text.length; i++) {
    if (text.startsWith("```", i)) {
      inCode = !inCode;
      i += 2;
      continue;
    }
    if (inCode) continue;
    const c = text[i];
    const next = text[i + 1];
    if (c === "\n" || (".!?…".includes(c ?? "") && next !== undefined && /\s/.test(next))) end = i + 1;
  }
  return end;
}

export type StreamStep =
  | { kind: "wait" }
  | { kind: "start"; text: string; sent: number }
  | { kind: "append"; text: string; sent: number };

/** What to do with a streaming reply, given how much of it was already sent. */
export function nextChunk(text: string, sent: number, started: boolean): StreamStep {
  const end = speakableEnd(text);
  if (end <= sent) return { kind: "wait" };
  const chunk = text.slice(sent, end);
  if (!started) {
    if (chunk.trim().length < FIRST_CHUNK_CHARS) return { kind: "wait" };
    return { kind: "start", text: chunk, sent: end };
  }
  return { kind: "append", text: chunk, sent: end };
}
