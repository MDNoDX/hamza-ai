import { Card, EmptyState, Skeleton } from "@hamza/ui";
import { useCallback, useEffect, useId, useState } from "react";
import type { AsrOptionView, VoiceSettingsView } from "@hamza/ipc-types";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";

type Load = { kind: "loading" } | { kind: "unavailable" } | { kind: "error"; code: string } | { kind: "ready"; v: VoiceSettingsView };

const OFF = "off";
const keyOf = (o: { provider: string; model: string }) => `${o.provider}/${o.model}`;

/** Speech-to-text model choice. Off by default; every cloud option says where the audio goes. */
export function VoiceCard() {
  const { t, errorMessage } = useI18n();
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [error, setError] = useState<string | null>(null);
  const name = useId();

  const refresh = useCallback(() => {
    if (!isTauri()) {
      setLoad({ kind: "unavailable" });
      return;
    }
    void ipc
      .voiceSettings()
      .then((v) => setLoad({ kind: "ready", v }))
      .catch((e: unknown) => setLoad({ kind: "error", code: errorCode(e) }));
  }, []);
  useEffect(refresh, [refresh]);

  const choose = (value: string, options: AsrOptionView[]) => {
    setError(null);
    const o = options.find((x) => keyOf(x) === value);
    ipc
      .voiceSetAsr(o ? { provider: o.provider, model: o.model } : null)
      .then((v) => setLoad({ kind: "ready", v }))
      .catch((e: unknown) => setError(errorCode(e)));
  };

  return (
    <Card title={t("voice.title")} description={t("voice.description")} busy={load.kind === "loading"} className="settings__wide">
      {load.kind === "loading" && <Skeleton lines={2} />}
      {load.kind === "unavailable" && (
        <EmptyState title={t("providers.unavailableTitle")}>
          <p>{t("providers.unavailableBody")}</p>
        </EmptyState>
      )}
      {load.kind === "error" && (
        <p className="provider__result" role="alert">
          {errorMessage(load.code)}
        </p>
      )}
      {load.kind === "ready" && (
        <fieldset className="voice-opts">
          <legend className="voice-opts__legend">{t("voice.asrLabel")}</legend>
          <label className="voice-opt">
            <input
              type="radio"
              name={name}
              value={OFF}
              checked={load.v.asr === null}
              onChange={() => choose(OFF, load.v.options)}
            />
            <span className="voice-opt__title">{t("voice.off")}</span>
          </label>
          {load.v.options.map((o) => {
            const k = keyOf(o);
            return (
              <label key={k} className="voice-opt">
                <input
                  type="radio"
                  name={name}
                  value={k}
                  checked={load.v.asr !== null && keyOf(load.v.asr) === k}
                  onChange={() => choose(k, load.v.options)}
                />
                <span className="voice-opt__title">
                  <span data-raw lang="en">
                    {o.providerName} · {o.modelName}
                  </span>
                </span>
                {o.cloud && <span className="voice-opt__note">{t("voice.cloudNote")}</span>}
                {o.mayTrainOnData === true && <span className="voice-opt__warn">{t("voice.trains")}</span>}
                {!o.keyPresent && <span className="voice-opt__warn">{t("voice.noKey")}</span>}
              </label>
            );
          })}
          {load.v.options.length === 0 && <p className="muted">{t("voice.noOptions")}</p>}
        </fieldset>
      )}
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
    </Card>
  );
}
