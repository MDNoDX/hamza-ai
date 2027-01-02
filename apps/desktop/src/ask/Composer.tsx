import { Button } from "@hamza/ui";
import { useCallback, useEffect, useId, useRef, useState, type FormEvent, type KeyboardEvent, type ReactNode } from "react";
import { useI18n } from "../i18n";
import { SendIcon } from "../components/icons";
import { onSummon } from "../voice/summon";

/** Text to put into the field (a new `seq` once); the owner still reads, edits and sends it. */
export interface ComposerInsert {
  seq: number;
  text: string;
  /** If the field holds exactly one of these, it is replaced instead of continued. */
  replaces?: readonly string[];
  focus?: boolean;
}

/** The latest insert and a way to add the next one. */
export function useInsert(first?: string | null): [ComposerInsert | null, (next: Omit<ComposerInsert, "seq">) => void] {
  const [insert, setInsert] = useState<ComposerInsert | null>(() => (first ? { seq: 1, text: first } : null));
  const add = useCallback((next: Omit<ComposerInsert, "seq">) => setInsert((cur) => ({ ...next, seq: (cur?.seq ?? 0) + 1 })), []);
  return [insert, add];
}

export interface ComposerProps {
  /** Missing until a chat capability is wired; the send button stays disabled without it. */
  onSend?: (text: string) => void;
  /** Why sending is not possible, shown under the field and linked for screen readers. */
  disabledReason?: string;
  busy?: boolean;
  /** Replaces the default hint (e.g. while a reply is running). */
  hint?: string;
  /** Dictated or example text. */
  insert?: ComposerInsert;
  /** The "call HAMZA" key focuses this field (only the chat page's one). */
  answersSummon?: boolean;
  /** Extra control next to the send button (push-to-talk). */
  voice?: ReactNode;
}

export function Composer({ onSend, disabledReason, busy = false, hint, insert, answersSummon = true, voice }: ComposerProps) {
  const { t } = useI18n();
  const [text, setText] = useState("");
  const field = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    if (!insert?.text) return;
    setText((cur) => (!cur.trim() || insert.replaces?.includes(cur) ? insert.text : `${cur.trimEnd()} ${insert.text}`));
    if (insert.focus) field.current?.focus();
  }, [insert]);
  // After the shell has moved the focus to the new page's title.
  useEffect(
    () => (answersSummon ? onSummon("composer", () => setTimeout(() => field.current?.focus())) : undefined),
    [answersSummon],
  );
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
