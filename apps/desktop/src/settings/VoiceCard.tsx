import { Card, EmptyState, Skeleton } from "@hamza/ui";
import { useCallback, useEffect, useId, useState } from "react";
import type { VoiceChoiceView, VoiceModelView, VoiceSettingsView } from "@hamza/ipc-types";
import { errorCode } from "../core";
import { useI18n, type MessageKey } from "../i18n";
import { ipc, isTauri } from "../ipc";

type Load = { kind: "loading" } | { kind: "unavailable" } | { kind: "error"; code: string } | { kind: "ready"; v: VoiceSettingsView };

const OFF = "off";
const keyOf = (o: { provider: string; model: string }) => `${o.provider}/${o.model}`;

/** Speech-to-text and read-aloud model choices. Both off by default; cloud options say what leaves the Mac. */
export function VoiceCard() {
  const { t, errorMessage } = useI18n();
  const wakeId = useId();
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [error, setError] = useState<string | null>(null);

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

  const save = (p: Promise<VoiceSettingsView>) => {
    setError(null);
    p.then((v) => setLoad({ kind: "ready", v })).catch((e: unknown) => setError(errorCode(e)));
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
        <>
          <ModelChoice
            legend="voice.asrLabel"
            cloudNote="voice.cloudNote"
            options={load.v.options}
            selected={load.v.asr}
            onChoose={(c) => save(ipc.voiceSetAsr(c))}
          />
          <div className="memory__options">
            <label htmlFor={wakeId} className="providers__toggle">
              <input
                id={wakeId}
                type="checkbox"
                checked={load.v.wake}
                disabled={!load.v.wakeAvailable}
                onChange={(e) => save(ipc.voiceSetWake(e.target.checked))}
              />
              {t("voice.wake")}
            </label>
            <p className="provider__meta">{t(load.v.wakeAvailable ? "voice.wakeHint" : "voice.wakeNeedsLocal")}</p>
          </div>
          <ModelChoice
            legend="voice.ttsLabel"
            cloudNote="voice.ttsCloudNote"
            options={load.v.ttsOptions}
            selected={load.v.tts}
            onChoose={(c) => save(ipc.voiceSetTts(c))}
          />
        </>
      )}
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
    </Card>
  );
}

function ModelChoice({
  legend,
  cloudNote,
  options,
  selected,
  onChoose,
}: {
  legend: MessageKey;
  cloudNote: MessageKey;
  options: VoiceModelView[];
  selected: VoiceChoiceView | null;
  onChoose: (choice: VoiceChoiceView | null) => void;
}) {
  const { t } = useI18n();
  const name = useId();
  const current = selected ? keyOf(selected) : OFF;
  return (
    <fieldset className="voice-opts">
      <legend className="voice-opts__legend">{t(legend)}</legend>
      <label className="voice-opt">
        <input type="radio" name={name} value={OFF} checked={current === OFF} onChange={() => onChoose(null)} />
        <span className="voice-opt__title">{t("voice.off")}</span>
      </label>
      {options.map((o) => {
        const k = keyOf(o);
        return (
          <label key={k} className="voice-opt">
            <input
              type="radio"
              name={name}
              value={k}
              checked={current === k}
              onChange={() => onChoose({ provider: o.provider, model: o.model })}
            />
            <span className="voice-opt__title">
              <span data-raw lang="en">
                {o.providerName} · {o.modelName}
              </span>
            </span>
            {o.cloud && <span className="voice-opt__note">{t(cloudNote)}</span>}
            {o.mayTrainOnData === true && <span className="voice-opt__warn">{t("voice.trains")}</span>}
            {!o.keyPresent && <span className="voice-opt__warn">{t("voice.noKey")}</span>}
          </label>
        );
      })}
      {options.length === 0 && <p className="muted">{t("voice.noOptions")}</p>}
    </fieldset>
  );
}
