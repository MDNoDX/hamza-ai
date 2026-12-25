import { Button, VirtualList } from "@hamza/ui";
import { useEffect, useState } from "react";
import { useI18n } from "../i18n";
import type { Message } from "./conversation";
import { Markdown } from "./Markdown";

/** Copies the reply as the model wrote it. */
function CopyButton({ text }: { text: string }) {
  const { t } = useI18n();
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 2000);
    return () => clearTimeout(timer);
  }, [copied]);
  return (
    <Button
      variant="ghost"
      size="sm"
      className="msg__copy"
      onClick={() => void navigator.clipboard.writeText(text).then(() => setCopied(true), () => undefined)}
    >
      {copied ? t("messages.copied") : t("messages.copy")}
    </Button>
  );
}

export function MessageBubble({ message }: { message: Message }) {
  const { t, errorMessage } = useI18n();
  const who = message.role === "user" ? t("messages.you") : t("messages.assistant");
  return (
    <article className={`msg msg--${message.role}`} data-status={message.status} aria-label={t("messages.said", { who })}>
      <p className="msg__who">{who}</p>
      <div className="msg__text">
        {message.role === "assistant" ? <Markdown text={message.text} /> : message.text}
        {message.status === "streaming" && (
          <>
            <span className="msg__caret" aria-hidden="true" />
            <span className="sr-only">{t("messages.replying")}</span>
          </>
        )}
      </div>
      {message.role === "assistant" && message.status === "complete" && message.text !== "" && <CopyButton text={message.text} />}
      {message.status === "error" && (
        <p className="msg__note msg__note--error" role="alert">
          {t("messages.failed", {
            error: message.errorCode ? errorMessage(message.errorCode) : (message.error ?? t("common.unknownError")),
          })}
        </p>
      )}
      {message.status === "cancelled" && <p className="msg__note">{t("messages.stopped")}</p>}
    </article>
  );
}

/** Virtualized, anchored to the newest message; announced politely while streaming. */
export function MessageList({ messages }: { messages: readonly Message[] }) {
  const { t } = useI18n();
  return (
    <VirtualList
      items={messages}
      label={t("messages.listLabel")}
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
