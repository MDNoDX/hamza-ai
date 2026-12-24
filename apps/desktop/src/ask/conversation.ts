/**
 * Conversation state for Ask HAMZA, shaped for streamed replies. Phase 3 has no backend: the
 * page starts empty and nothing dispatches assistant events until Phase 4 wires a provider.
 */
export type Role = "user" | "assistant";
export type MessageStatus = "streaming" | "complete" | "error" | "cancelled";

export interface Message {
  id: string;
  role: Role;
  text: string;
  status: MessageStatus;
  /** Error detail for status "error" (technical; shown only when there is no code). */
  error?: string;
  /** `IpcError.code` / provider error class; selects the localized `errors.<code>` text. */
  errorCode?: string;
}

export type ConversationEvent =
  | { type: "user"; id: string; text: string }
  | { type: "assistant-start"; id: string }
  | { type: "assistant-delta"; id: string; text: string }
  | { type: "assistant-done"; id: string }
  /** The run goes on in a new message: keep what was said, drop an empty bubble. */
  | { type: "assistant-next"; id: string }
  | { type: "assistant-error"; id: string; message: string; code?: string }
  | { type: "assistant-cancel"; id: string };

export interface Conversation {
  messages: Message[];
}

export const emptyConversation: Conversation = { messages: [] };

function update(state: Conversation, id: string, fn: (m: Message) => Message): Conversation {
  let changed = false;
  const messages = state.messages.map((m) => {
    // Only a streaming assistant message can change; finished ones are immutable.
    if (m.id !== id || m.role !== "assistant" || m.status !== "streaming") return m;
    changed = true;
    return fn(m);
  });
  return changed ? { messages } : state;
}

export function conversationReducer(state: Conversation, event: ConversationEvent): Conversation {
  switch (event.type) {
    case "user": {
      const text = event.text.trim();
      if (!text || state.messages.some((m) => m.id === event.id)) return state;
      return { messages: [...state.messages, { id: event.id, role: "user", text, status: "complete" }] };
    }
    case "assistant-start":
      if (state.messages.some((m) => m.id === event.id)) return state;
      return { messages: [...state.messages, { id: event.id, role: "assistant", text: "", status: "streaming" }] };
    case "assistant-delta":
      return update(state, event.id, (m) => ({ ...m, text: m.text + event.text }));
    case "assistant-done":
      return update(state, event.id, (m) => ({ ...m, status: "complete" }));
    case "assistant-next":
      if (state.messages.some((m) => m.id === event.id && m.status === "streaming" && m.text === "")) {
        return { messages: state.messages.filter((m) => m.id !== event.id) };
      }
      return update(state, event.id, (m) => ({ ...m, status: "complete" }));
    case "assistant-error":
      return update(state, event.id, (m) => ({
        ...m,
        status: "error",
        error: event.message,
        ...(event.code ? { errorCode: event.code } : {}),
      }));
    case "assistant-cancel":
      return update(state, event.id, (m) => ({ ...m, status: "cancelled" }));
  }
}

export function isStreaming(state: Conversation): boolean {
  return state.messages.some((m) => m.status === "streaming");
}
