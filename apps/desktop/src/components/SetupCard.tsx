import { Button, Card } from "@hamza/ui";
import { useCallback, useEffect, useState } from "react";
import type { ProviderView } from "@hamza/ipc-types";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { hrefFor } from "../router";

/** Terminal commands, the same in every language. */
const PULL = "ollama pull qwen3:8b";
const PULL_SMALL = "ollama pull qwen3:4b";

/** First steps for a new owner: shown only while the core reports no model that can answer. */
export function SetupCard() {
  const { t } = useI18n();
  const [providers, setProviders] = useState<ProviderView[] | null>(null);
  const [checking, setChecking] = useState(false);
  const check = useCallback(() => {
    if (!isTauri()) return;
    setChecking(true);
    void ipc
      .providersList()
      .then(setProviders)
      .catch(() => undefined)
      .finally(() => setChecking(false));
  }, []);
  useEffect(() => {
    check();
    // Back from installing Ollama or a model: look again.
    window.addEventListener("focus", check);
    return () => window.removeEventListener("focus", check);
  }, [check]);

  // The voice server is not a chat model.
  if (!providers || providers.some((p) => p.usable && p.id !== "ai-voice")) return null;
  const ollama = providers.find((p) => p.id === "ollama");
  return (
    <Card title={t("home.setup.title")} description={t("home.setup.lead")} className="setup">
      <h3 className="setup__title">{t("home.setup.localTitle")}</h3>
      <p>{t(ollama?.reachable ? "home.setup.localRunning" : "home.setup.localInstall")}</p>
      <p>
        {t("home.setup.localModel")} <code>{PULL}</code>
      </p>
      <p>
        {t("home.setup.localSmall")} <code>{PULL_SMALL}</code>
      </p>
      <h3 className="setup__title">{t("home.setup.cloudTitle")}</h3>
      <p>{t("home.setup.cloudBody")}</p>
      <div className="setup__actions">
        <Button variant="primary" size="sm" disabled={checking} onClick={check}>
          {t("home.setup.recheck")}
        </Button>
        <a href={hrefFor("settings")}>{t("home.setup.openSettings")}</a>
      </div>
    </Card>
  );
}
