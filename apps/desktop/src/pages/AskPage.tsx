import { EmptyState, Skeleton, StatusBadge } from "@hamza/ui";
import { useReducer } from "react";
import { Composer } from "../ask/Composer";
import { conversationReducer, emptyConversation, isStreaming } from "../ask/conversation";
import { MessageList } from "../ask/MessageList";
import { pickCapabilities, useCore, type CoreState } from "../core";
import { CoreNotice } from "../components/CoreNotice";
import { AskIcon, ShieldIcon } from "../components/icons";
import { useI18n, type I18n } from "../i18n";
import { DESTINATIONS } from "../navigation";
import { presentStatus } from "../status";

const CHAT_IDS = DESTINATIONS.ask.capabilities;

/** Why the composer cannot send, from the registry. Phase 3 never wires a send handler. */
export function chatDisabledReason(state: CoreState, i18n: I18n): string {
  const { t } = i18n;
  if (state.kind === "loading") return t("ask.checking");
  if (state.kind !== "ready") return t("ask.noCore");
  const { found } = pickCapabilities(state.capabilities, CHAT_IDS);
  if (found.length === 0) return t("ask.noChat");
  const parts = found.map((c) =>
    t("ask.part", {
      title: i18n.capabilityTitle(c.id, c.title),
      status: presentStatus(c.status, c, i18n).label,
    }),
  );
  return t("ask.notConnectedYet", { parts: parts.join(" · ") });
}

export function AskPage() {
  const { state } = useCore();
  // No provider is wired in Phase 3, so nothing dispatches; the list stays empty.
  const [conversation] = useReducer(conversationReducer, emptyConversation);
  const i18n = useI18n();
  const reason = chatDisabledReason(state, i18n);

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
  const { t } = useI18n();
  return (
    <div className="ask-welcome">
      <div className="ask-welcome__mark" aria-hidden="true">
        <AskIcon size={26} />
      </div>
      <h2 className="ask-welcome__title">{t("ask.welcomeTitle")}</h2>
      <p className="ask-welcome__lead">
        {t("ask.welcomeLead")}
      </p>
      <div className="ask-welcome__status" aria-busy={state.kind === "loading" || undefined}>
        {state.kind === "loading" && (
          <>
            <span className="sr-only">{t("ask.loading")}</span>
            <Skeleton lines={2} />
          </>
        )}
        <CoreNotice state={state} subject="chat" />
        {state.kind === "ready" && <ChatStatuses state={state} />}
      </div>
      <EmptyState title={t("ask.approvalsTitle")} icon={<ShieldIcon size={18} />}>
        <p>{t("ask.approvalsBody")}</p>
      </EmptyState>
    </div>
  );
}

function ChatStatuses({ state }: { state: Extract<CoreState, { kind: "ready" }> }) {
  const i18n = useI18n();
  const { found, unknown } = pickCapabilities(state.capabilities, CHAT_IDS);
  return (
    <ul className="chat-status">
      {found.map((cap) => {
        const s = presentStatus(cap.status, cap, i18n);
        return (
          <li key={cap.id} className="chat-status__item">
            <div>
              <p className="chat-status__title">{i18n.capabilityTitle(cap.id, cap.title)}</p>
              <p className="chat-status__desc">{s.detail ?? i18n.capabilityDescription(cap.id, cap.description)}</p>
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
          <StatusBadge tone="neutral" label={i18n.t("common.notRegistered")} />
        </li>
      ))}
    </ul>
  );
}
