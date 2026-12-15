/**
 * Text another page hands to the Ask composer (e.g. "summarize this document"). It is only put
 * into the field; the owner still reads, edits and sends it themself.
 */
let pending: string | null = null;

export function setAskDraft(text: string): void {
  pending = text;
}

/** The waiting text, once (cleared on read). */
export function takeAskDraft(): string | null {
  const text = pending;
  pending = null;
  return text;
}
