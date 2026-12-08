import { Button } from "@hamza/ui";
import { useState } from "react";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc } from "../ipc";
import { useMic } from "./mic";

type Phase = { kind: "idle" } | { kind: "recording" } | { kind: "transcribing" } | { kind: "error"; code: string };

/**
 * Push-to-talk as a toggle (keyboard and screen-reader friendly): first press opens the mic if
 * needed and starts a clip, second press turns the clip into text. The text goes into the
 * composer; the user reads it and sends it.
 */
export function TalkButton({ localOnly, onText }: { localOnly: boolean; onText: (text: string) => void }) {
  const { t, errorMessage } = useI18n();
  const mic = useMic();
  const [phase, setPhase] = useState<Phase>({ kind: "idle" });

  const begin = async () => {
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
    try {
      const r = await ipc.voicePttStop(localOnly);
      if (r.text.trim()) {
        onText(r.text.trim());
        setPhase({ kind: "idle" });
      } else {
        setPhase({ kind: "error", code: "no_speech" });
      }
    } catch (e) {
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
