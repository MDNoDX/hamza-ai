import { Button } from "@hamza/ui";
import { useEffect, useId, useRef, useState, type FormEvent, type KeyboardEvent, type ReactNode } from "react";
import { useI18n } from "../i18n";
import { SendIcon } from "../components/icons";
import { onSummon } from "../voice/summon";

export interface ComposerProps {
  /** Missing until a chat capability is wired; the send button stays disabled without it. */
  onSend?: (text: string) => void;
  /** Why sending is not possible, shown under the field and linked for screen readers. */
  disabledReason?: string;
  busy?: boolean;
  /** Replaces the default hint (e.g. while a reply is running). */
  hint?: string;
  /** Dictated text to append to the field (a new `seq` appends once); the user still sends. */
  dictated?: { seq: number; text: string };
  /** Extra control next to the send button (push-to-talk). */
  voice?: ReactNode;
}

export function Composer({ onSend, disabledReason, busy = false, hint, dictated, voice }: ComposerProps) {
  const { t } = useI18n();
  const [text, setText] = useState("");
  useEffect(() => {
    if (dictated && dictated.text) setText((cur) => (cur.trim() ? `${cur.trimEnd()} ${dictated.text}` : dictated.text));
  }, [dictated]);
  const field = useRef<HTMLTextAreaElement>(null);
  // After the shell has moved the focus to the new page's title.
  useEffect(() => onSummon("composer", () => setTimeout(() => field.current?.focus())), []);
  const reasonId = useId();
  const canSend = Boolean(onSend) && !busy && text.trim().length > 0;

  const submit = (event?: FormEvent) => {
    event?.preventDefault();
    if (!canSend || !onSend) return;
    onSend(text.trim());
    setText("");
  };

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      submit();
    }
  };

  return (
    <form className="composer" onSubmit={submit} aria-label={t("composer.formLabel")}>
      <label className="sr-only" htmlFor={`${reasonId}-input`}>
        {t("composer.inputLabel")}
      </label>
      <textarea
        ref={field}
        id={`${reasonId}-input`}
        className="composer__input"
        rows={1}
        placeholder={t("composer.placeholder")}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={onKeyDown}
        aria-describedby={disabledReason ? reasonId : undefined}
      />
      <div className="composer__bar">
        {disabledReason ? (
          <p id={reasonId} className="composer__reason">
            {disabledReason}
          </p>
        ) : (
          <p className="composer__hint">{hint ?? t("composer.hint")}</p>
        )}
        {voice}
        <Button type="submit" variant="primary" size="sm" disabled={!canSend} aria-label={t("composer.sendAria")}>
          <SendIcon size={16} />
        </Button>
      </div>
    </form>
  );
}
