import { VirtualList } from "@hamza/ui";
import type { Message } from "./conversation";

export function MessageBubble({ message }: { message: Message }) {
  const who = message.role === "user" ? "You" : "HAMZA";
  return (
    <article className={`msg msg--${message.role}`} data-status={message.status} aria-label={`${who} said`}>
      <p className="msg__who">{who}</p>
      <div className="msg__text">
        {message.text}
        {message.status === "streaming" && (
          <>
            <span className="msg__caret" aria-hidden="true" />
            <span className="sr-only">HAMZA is replying…</span>
          </>
        )}
      </div>
      {message.status === "error" && (
        <p className="msg__note msg__note--error" role="alert">
          Reply failed: {message.error ?? "unknown error"}
        </p>
      )}
      {message.status === "cancelled" && <p className="msg__note">Stopped.</p>}
    </article>
  );
}

/** Virtualized, anchored to the newest message; announced politely while streaming. */
export function MessageList({ messages }: { messages: readonly Message[] }) {
  return (
    <VirtualList
      items={messages}
      label="Conversation"
      live="polite"
      anchorToEnd
      gap={12}
      estimateSize={88}
      getKey={(m) => m.id}
      renderItem={(m) => <MessageBubble message={m} />}
      className="msg-list"
    />
  );
}
