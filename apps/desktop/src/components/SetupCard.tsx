import type { ProviderView } from "@hamza/ipc-types";
import { Button, Card } from "@hamza/ui";
import { useCallback, useEffect, useState } from "react";
import { useCoreActions } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { hrefFor } from "../router";
import { CopyText } from "./CopyText";
import { LanguageChoice } from "./LanguageChoice";

/** The same in every language. */
const OLLAMA_SITE = "https://ollama.com/download";
const PULL = "ollama pull qwen3:8b";
const PULL_SMALL = "ollama pull qwen3:4b";

/**
 * The two ways to get a model, for an owner who has none. The page shows it while the registry
 * reports no chat; a check that finds one updates the registry, and the page moves on by itself.
 */
export function SetupCard({ language = false }: { language?: boolean }) {
  const { t } = useI18n();
  const { refresh } = useCoreActions();
  const [ollama, setOllama] = useState<ProviderView | undefined>();
  const [check, setCheck] = useState<"idle" | "checking" | "none">("idle");

  const look = useCallback(async () => {
    if (!isTauri()) return;
    const list = await ipc.providersList().catch(() => null);
    if (list) setOllama(list.find((p) => p.id === "ollama"));
  }, []);
  useEffect(() => {
    void look();
    // Back from installing Ollama: the next step changes (the core looks for a model itself).
    const onFocus = () => void look();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [look]);

  const recheck = async () => {
    setCheck("checking");
    await Promise.all([look(), refresh?.()]);
    setCheck("none"); // Found one? Then this card is already gone.
  };

  return (
    <Card
      title={t("home.setup.title")}
      description={t("home.setup.lead")}
      className="setup"
      aside={language ? <LanguageChoice compact /> : undefined}
    >
      <div className="setup__ways">
        <section className="setup__way" aria-labelledby="setup-cloud">
          <h3 id="setup-cloud" className="setup__title">
            {t("home.setup.cloudTitle")}
          </h3>
          <p>{t("home.setup.cloudFor")}</p>
          <p className="muted">{t("home.setup.cloudBody")}</p>
          <p>
            <a className="hz-button hz-button--primary hz-button--md" href={hrefFor("settings", "models")}>
              {t("home.setup.cloudAction")}
            </a>
          </p>
        </section>
        <section className="setup__way" aria-labelledby="setup-local">
          <h3 id="setup-local" className="setup__title">
            {t("home.setup.localTitle")}
          </h3>
          <p>{t("home.setup.localFor")}</p>
          {ollama?.reachable ? (
            <p>{t("home.setup.localRunning")}</p>
          ) : (
            <div>
              <p className="muted">{t("home.setup.localInstall")}</p>
              <CopyText text={OLLAMA_SITE} />
            </div>
          )}
          <div>
            <p className="muted">{t("home.setup.localModel")}</p>
            <CopyText text={PULL} />
          </div>
          <div>
            <p className="muted">{t("home.setup.localSmall")}</p>
            <CopyText text={PULL_SMALL} />
          </div>
          <p>{t("home.setup.localQuality")}</p>
          <p>
            <Button disabled={check === "checking"} onClick={() => void recheck()}>
              {t("home.setup.recheck")}
            </Button>
          </p>
          <p className="setup__result" role="status">
            {check === "checking" ? t("home.setup.checking") : check === "none" ? t("home.setup.stillNone") : ""}
          </p>
        </section>
      </div>
    </Card>
  );
}
