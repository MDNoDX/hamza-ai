import { Button } from "@hamza/ui";
import { useEffect, useRef } from "react";
import { useI18n } from "../i18n";
import { useSpeech } from "./speech";
import { onSummon } from "./summon";
import { useHandsFree } from "./useHandsFree";

/** Hands-free switch of the Ask page: each finished spoken turn is sent as a message. */
export function HandsFree({ localOnly, onSend }: { localOnly: boolean; onSend: (text: string) => void }) {
  const { t, errorMessage } = useI18n();
  const speech = useSpeech();
  const listen = useHandsFree({ localOnly, onText: onSend });
  const { phase, error, wake, start, stop } = listen;

  // The "call HAMZA" key: start listening, or start over (being called needs no wake word).
  const latest = useRef(listen);
  latest.current = listen;
  useEffect(
    () =>
      onSummon("handsFree", () => {
        const now = latest.current;
        if (now.phase === "off" || now.phase === "listening" || now.phase === "woke") void now.start();
      }),
    [],
  );

  const on = phase !== "off";
  const speaking = speech.status.kind === "playing" || speech.status.kind === "preparing";
  const status =
    phase === "off" || phase === "starting"
      ? null
      : speaking
        ? t("handsFree.paused")
        : wake && phase === "listening"
          ? t("handsFree.listeningWake")
          : t(`handsFree.${phase}`);

  return (
    <span className="talk">
      {error && (
        <span className="talk__msg" role="alert">
          {errorMessage(error)}
        </span>
      )}
      {status && (
        <span className="talk__msg" role="status">
          {status}
        </span>
      )}
      <Button
        type="button"
        variant={on ? "primary" : "ghost"}
        size="sm"
        aria-pressed={on}
        disabled={phase === "starting"}
        onClick={() => (on ? stop() : void start())}
      >
        {t("handsFree.toggle")}
      </Button>
    </span>
  );
}
