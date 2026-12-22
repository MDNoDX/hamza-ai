/**
 * "Call HAMZA" (the global key): the app goes to Ask, the field gets the focus and hands-free
 * listening starts. The Ask page may mount only after the call, so each part catches up once.
 */
type Part = "composer" | "handsFree";
type Listener = () => void;

/** A call waits this long for the Ask page to appear. */
const WAIT_MS = 10_000;

const listeners = new Map<Part, Listener>();
const handled = new Map<Part, number>();
let call = 0;
let calledAt = 0;

export function requestSummon(): void {
  call++;
  calledAt = Date.now();
  for (const [part, listener] of listeners) {
    handled.set(part, call);
    listener();
  }
}

export function onSummon(part: Part, listener: Listener): () => void {
  listeners.set(part, listener);
  if (call > 0 && handled.get(part) !== call && Date.now() - calledAt < WAIT_MS) {
    handled.set(part, call);
    listener();
  }
  return () => {
    if (listeners.get(part) === listener) listeners.delete(part);
  };
}
