import { Button } from "@hamza/ui";
import { useId, useState, type FormEvent, type KeyboardEvent } from "react";
import { useI18n } from "../i18n";
import { SendIcon } from "../components/icons";

export interface ComposerProps {
  /** Missing until a chat capability is wired; the send button stays disabled without it. */
  onSend?: (text: string) => void;
  /** Why sending is not possible, shown under the field and linked for screen readers. */
  disabledReason?: string;
  busy?: boolean;
  /** Replaces the default hint (e.g. while a reply is running). */
  hint?: string;
}

export function Composer({ onSend, disabledReason, busy = false, hint }: ComposerProps) {
  const { t } = useI18n();
  const [text, setText] = useState("");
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
        <Button type="submit" variant="primary" size="sm" disabled={!canSend} aria-label={t("composer.sendAria")}>
          <SendIcon size={16} />
        </Button>
      </div>
    </form>
  );
}
