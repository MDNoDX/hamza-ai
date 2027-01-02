import { Button, VirtualList } from "@hamza/ui";
import { useCopy } from "../components/CopyText";
import { useI18n } from "../i18n";
import { hrefFor } from "../router";
import type { Message } from "./conversation";
import { Markdown } from "./Markdown";

/** Copies the reply as the model wrote it. */
function CopyButton({ text }: { text: string }) {
  const { t } = useI18n();
  const { copied, copy } = useCopy(text);
  return (
    <Button variant="ghost" size="sm" className="msg__copy" onClick={copy}>
      {copied ? t("messages.copied") : t("messages.copy")}
    </Button>
  );
}

/** Failures that sending again cannot fix before something changes in the model settings. */
const MODEL_ERRORS = new Set(["provider_auth", "provider_billing", "model_not_found", "budget_exceeded", "no_eligible_model"]);

export function MessageBubble({ message, onRetry }: { message: Message; onRetry?: (() => void) | undefined }) {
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
      {(message.status === "error" || message.status === "cancelled") && (
        <div className="msg__actions">
          {onRetry && (
            <Button size="sm" onClick={onRetry}>
              {t("messages.retry")}
            </Button>
          )}
          {message.errorCode && MODEL_ERRORS.has(message.errorCode) && (
            <a href={hrefFor("settings", "models")}>{t("messages.fixModel")}</a>
          )}
        </div>
      )}
    </article>
  );
}

/** Virtualized, anchored to the newest message; announced politely while streaming. */
export function MessageList({ messages, onRetry }: { messages: readonly Message[]; onRetry?: ((text: string) => void) | undefined }) {
  const { t } = useI18n();
  // Only the newest answer can be asked for again; its question is the last thing the owner said.
  const last = messages[messages.length - 1];
  const question = last?.role === "assistant" ? [...messages].reverse().find((m) => m.role === "user") : undefined;
  return (
    <VirtualList
      items={messages}
      label={t("messages.listLabel")}
      live="polite"
      anchorToEnd
      gap={12}
      estimateSize={88}
      getKey={(m) => m.id}
      renderItem={(m) => <MessageBubble message={m} onRetry={m === last && question && onRetry ? () => onRetry(question.text) : undefined} />}
      className="msg-list"
    />
  );
}
