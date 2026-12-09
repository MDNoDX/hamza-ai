import { Button } from "@hamza/ui";
import { useEffect, useRef, useState } from "react";
import type { AskState } from "../ask/run";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { useSpeech } from "./speech";
import { voiceTrace } from "./trace";

/** Read-aloud controls for the Ask page; hidden until a read-aloud model is chosen in Settings. */
export function ReadAloud({ ask, localOnly }: { ask: AskState; localOnly: boolean }) {
  const { t, errorMessage } = useI18n();
  const speech = useSpeech();
  const [configured, setConfigured] = useState(false);
  const runId = ask.run.runId;
  const previousRun = useRef(runId);

  useEffect(() => {
    if (!isTauri()) return;
    void ipc
      .voiceSettings()
      .then((v) => setConfigured(v.tts !== null))
      .catch(() => setConfigured(false));
  }, []);

  const messages = ask.conversation.messages;
  const last = messages[messages.length - 1];
  const readable = runId === null && last?.role === "assistant" && last.status === "complete" && last.text.trim() !== "";

  // Auto-read: start at the first sentences while the reply streams, finish when it completes.
  const { autoRead, follow } = speech;
  const streaming = runId !== null && last?.role === "assistant" && last.status === "streaming";
  useEffect(() => {
    if (configured && autoRead && streaming && last) follow(last.id, last.text, localOnly, "streaming");
  }, [configured, autoRead, streaming, last, follow, localOnly]);
  useEffect(() => {
    const finished = previousRun.current !== null && runId === null;
    previousRun.current = runId;
    if (!finished) return;
    if (configured && autoRead && readable && last) follow(last.id, last.text, localOnly, "complete");
    else {
      if (last?.role === "assistant") follow(last.id, last.text, localOnly, "ended");
      voiceTrace.replyNotSpoken();
    }
  }, [runId, configured, autoRead, readable, last, follow, localOnly]);

  if (!configured) return null;
  const busy = speech.status.kind === "preparing" || speech.status.kind === "playing";
  return (
    <span className="read-aloud">
      <label className="chat-toolbar__check">
        <input type="checkbox" checked={speech.autoRead} onChange={(e) => speech.setAutoRead(e.target.checked)} />
        <span>{t("readAloud.auto")}</span>
      </label>
      {busy ? (
        <Button variant="secondary" size="sm" onClick={() => void speech.stop()}>
          {speech.status.kind === "preparing" ? t("readAloud.preparing") : t("readAloud.stop")}
        </Button>
      ) : (
        <Button variant="ghost" size="sm" disabled={!readable} onClick={() => last && void speech.speak(last.id, last.text, localOnly)}>
          {t("readAloud.read")}
        </Button>
      )}
      {speech.status.kind === "error" && (
        <span className="talk__msg" role="alert">
          {errorMessage(speech.status.code)}
        </span>
      )}
    </span>
  );
}
