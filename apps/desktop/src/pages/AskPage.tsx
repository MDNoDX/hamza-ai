import { EmptyState, Skeleton, StatusBadge } from "@hamza/ui";
import { useReducer } from "react";
import { Composer } from "../ask/Composer";
import { conversationReducer, emptyConversation, isStreaming } from "../ask/conversation";
import { MessageList } from "../ask/MessageList";
import { pickCapabilities, useCore, type CoreState } from "../core";
import { CoreNotice } from "../components/CoreNotice";
import { AskIcon, ShieldIcon } from "../components/icons";
import { DESTINATIONS } from "../navigation";
import { presentStatus } from "../status";

const CHAT_IDS = DESTINATIONS.ask.capabilities;

/** Why the composer cannot send, from the registry. Phase 3 never wires a send handler. */
export function chatDisabledReason(state: CoreState): string {
  if (state.kind === "loading") return "Checking chat status…";
  if (state.kind !== "ready") return "Not connected: the HAMZA core is not available in this window.";
  const { found } = pickCapabilities(state.capabilities, CHAT_IDS);
  if (found.length === 0) return "Not connected: no chat capability is registered in this build.";
  const parts = found.map((c) => `${c.title}: ${presentStatus(c.status).label}`);
  return `Not connected yet — ${parts.join(" · ")}.`;
}

export function AskPage() {
  const { state } = useCore();
  // No provider is wired in Phase 3, so nothing dispatches; the list stays empty.
  const [conversation] = useReducer(conversationReducer, emptyConversation);
  const reason = chatDisabledReason(state);

  return (
    <div className="ask">
      <div className="ask__thread">
        {conversation.messages.length === 0 ? <AskWelcome state={state} /> : <MessageList messages={conversation.messages} />}
      </div>
      <div className="ask__composer">
        <Composer disabledReason={reason} busy={isStreaming(conversation)} />
      </div>
    </div>
  );
}

function AskWelcome({ state }: { state: CoreState }) {
  return (
    <div className="ask-welcome">
      <div className="ask-welcome__mark" aria-hidden="true">
        <AskIcon size={26} />
      </div>
      <h2 className="ask-welcome__title">Chat is not connected yet</h2>
      <p className="ask-welcome__lead">
        This is where you will talk to HAMZA. No model is wired up in this build, so nothing you type is sent anywhere.
      </p>
      <div className="ask-welcome__status" aria-busy={state.kind === "loading" || undefined}>
        {state.kind === "loading" && (
          <>
            <span className="sr-only">Loading chat status…</span>
            <Skeleton lines={2} />
          </>
        )}
        <CoreNotice state={state} subject="chat" />
        {state.kind === "ready" && <ChatStatuses state={state} />}
      </div>
      <EmptyState title="Approvals before actions" icon={<ShieldIcon size={18} />}>
        <p>
          When HAMZA wants to change something on your Mac, it will stop and show an approval card with the exact
          preview, the risk level and whether it can be undone. Nothing runs until you approve it.
        </p>
      </EmptyState>
    </div>
  );
}

function ChatStatuses({ state }: { state: Extract<CoreState, { kind: "ready" }> }) {
  const { found, unknown } = pickCapabilities(state.capabilities, CHAT_IDS);
  return (
    <ul className="chat-status">
      {found.map((cap) => {
        const s = presentStatus(cap.status);
        return (
          <li key={cap.id} className="chat-status__item">
            <div>
              <p className="chat-status__title">{cap.title}</p>
              <p className="chat-status__desc">{s.detail ?? cap.description}</p>
            </div>
            <StatusBadge tone={s.tone} label={s.label} />
          </li>
        );
      })}
      {unknown.map((id) => (
        <li key={id} className="chat-status__item">
          <p className="chat-status__title">
            <code>{id}</code>
          </p>
          <StatusBadge tone="neutral" label="Not registered" />
        </li>
      ))}
    </ul>
  );
}
