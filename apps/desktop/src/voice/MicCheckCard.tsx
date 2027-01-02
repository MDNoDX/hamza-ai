import { Button, Card } from "@hamza/ui";
import { useEffect, useRef, useState } from "react";
import { pickCapabilities, useCore } from "../core";
import { useI18n } from "../i18n";
import { orbAudio } from "../orb/orbState";
import { useMic } from "./mic";
import { MicProblem } from "./MicProblem";

/** Opens the microphone to see that it works, before a conversation. Only the level is used. */
export function MicCheckCard() {
  const { state } = useCore();
  const { t } = useI18n();
  const mic = useMic();
  const { status, start, stop } = mic;
  const on = status.kind === "on";

  // Opened here, closed here: leaving the page never leaves the microphone on.
  const opened = useRef(false);
  const close = useRef(stop);
  close.current = stop;
  useEffect(
    () => () => {
      if (opened.current) void close.current();
    },
    [],
  );

  const cap = state.kind === "ready" ? pickCapabilities(state.capabilities, ["voice.mic"]).found[0] : undefined;
  if (cap?.status.status !== "available") return null;
  return (
    <Card title={t("mic.checkTitle")} description={t("mic.checkLead")}>
      <div className="mic">
        <Button
          aria-pressed={on}
          disabled={status.kind === "starting"}
          onClick={() => {
            opened.current = !on;
            void (on ? stop() : start());
          }}
        >
          {status.kind === "starting" ? t("mic.starting") : on ? t("mic.stop") : t("mic.start")}
        </Button>
        {status.kind === "on" && (
          <>
            <Level />
            <p className="mic__meta">
              {t("mic.device")} <span data-raw>{status.device}</span>
            </p>
          </>
        )}
        <p className="mic__meta">{t("mic.note")}</p>
      </div>
      <MicProblem />
    </Card>
  );
}

function Level() {
  const { t } = useI18n();
  const [level, setLevel] = useState(0);
  useEffect(() => {
    const timer = setInterval(() => setLevel(orbAudio.current.level), 100);
    return () => clearInterval(timer);
  }, []);
  return <meter className="mic__level" min={0} max={1} value={level} aria-label={t("mic.level")} />;
}
