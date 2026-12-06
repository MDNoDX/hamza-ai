import { Button } from "@hamza/ui";
import { useId, useState, type FormEvent, type KeyboardEvent } from "react";
import { SendIcon } from "../components/icons";

export interface ComposerProps {
  /** Missing until a chat capability is wired; the send button stays disabled without it. */
  onSend?: (text: string) => void;
  /** Why sending is not possible, shown under the field and linked for screen readers. */
  disabledReason?: string;
  busy?: boolean;
}

export function Composer({ onSend, disabledReason, busy = false }: ComposerProps) {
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
    <form className="composer" onSubmit={submit} aria-label="Message HAMZA">
      <label className="sr-only" htmlFor={`${reasonId}-input`}>
        Message
      </label>
      <textarea
        id={`${reasonId}-input`}
        className="composer__input"
        rows={1}
        placeholder="Ask HAMZA anything…"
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
          <p className="composer__hint">Enter to send · Shift+Enter for a new line</p>
        )}
        <Button type="submit" variant="primary" size="sm" disabled={!canSend} aria-label="Send message">
          <SendIcon size={16} />
        </Button>
      </div>
    </form>
  );
}
