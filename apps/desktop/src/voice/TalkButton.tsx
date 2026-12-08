import { Button } from "@hamza/ui";
import { useState } from "react";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc } from "../ipc";
import { useMic } from "./mic";
import { useSpeech } from "./speech";
import { voiceTrace } from "./trace";

type Phase = { kind: "idle" } | { kind: "recording" } | { kind: "transcribing" } | { kind: "error"; code: string };

const AUTO_SEND_KEY = "hamza.autoSend";

function readAutoSend(): boolean {
  try {
    return window.localStorage.getItem(AUTO_SEND_KEY) === "1";
  } catch {
    return false;
  }
}

/**
 * Push-to-talk as a toggle (keyboard and screen-reader friendly): first press opens the mic if
 * needed and starts a clip, second press turns the clip into text. By default the text goes into
 * the composer for the user to read and send; with "send automatically" it is sent at once.
 * Pressing Talk while a reply is being read aloud stops the reading (button barge-in; echo
 * cancellation for hands-free barge-in arrives with the Phase 6 helper).
 */
export function TalkButton({
  localOnly,
  onText,
  onSend,
}: {
  localOnly: boolean;
  onText: (text: string) => void;
  onSend: (text: string) => void;
}) {
  const { t, errorMessage } = useI18n();
  const mic = useMic();
  const speech = useSpeech();
  const [phase, setPhase] = useState<Phase>({ kind: "idle" });
  const [autoSend, setAutoSendState] = useState(readAutoSend);

  const setAutoSend = (v: boolean) => {
    setAutoSendState(v);
    try {
      window.localStorage.setItem(AUTO_SEND_KEY, v ? "1" : "0");
    } catch {
      // Storage unavailable: the choice lasts for this session only.
    }
  };

  const begin = async () => {
    if (speech.status.kind === "playing" || speech.status.kind === "preparing") void speech.stop();
    setPhase({ kind: "recording" });
    if (mic.status.kind !== "on" && !(await mic.start())) {
      setPhase({ kind: "idle" }); // the mic shows its own message
      return;
    }
    try {
      await ipc.voicePttStart();
    } catch (e) {
      setPhase({ kind: "error", code: errorCode(e) });
    }
  };

  const finish = async () => {
    setPhase({ kind: "transcribing" });
    voiceTrace.speechEnded();
    try {
      const r = await ipc.voicePttStop(localOnly);
      const text = r.text.trim();
      if (!text) {
        voiceTrace.transcribed(null);
        setPhase({ kind: "error", code: "no_speech" });
        return;
      }
      voiceTrace.transcribed({ asrMs: r.asrMs, audioMs: r.audioMs });
      setPhase({ kind: "idle" });
      if (autoSend) onSend(text);
      else onText(text);
    } catch (e) {
      voiceTrace.transcribed(null);
      setPhase({ kind: "error", code: errorCode(e) });
    }
  };

  const recording = phase.kind === "recording";
  return (
    <span className="talk">
      {phase.kind === "error" && (
        <span className="talk__msg" role="alert">
          {errorMessage(phase.code)}
        </span>
      )}
      {phase.kind === "transcribing" && (
        <span className="talk__msg" role="status">
          {t("talk.transcribing")}
        </span>
      )}
      <label className="chat-toolbar__check">
        <input type="checkbox" checked={autoSend} onChange={(e) => setAutoSend(e.target.checked)} />
        <span>{t("talk.autoSend")}</span>
      </label>
      <Button
        type="button"
        variant={recording ? "primary" : "ghost"}
        size="sm"
        aria-pressed={recording}
        disabled={phase.kind === "transcribing"}
        onClick={() => void (recording ? finish() : begin())}
      >
        {recording ? t("talk.stop") : t("talk.start")}
      </Button>
    </span>
  );
}
