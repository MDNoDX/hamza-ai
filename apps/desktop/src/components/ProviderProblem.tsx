import { useEffect, useState } from "react";
import { chatAvailable, useCore } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { hrefFor } from "../router";

/** The local voice server is a provider too, but not a chat model. */
const VOICE_ONLY = "ai-voice";

export type Problem = { provider: string | null };

/**
 * A model is connected, but none can answer now (rejected key, no credit, budget reached).
 * The registry only knows that a key exists, so this asks the providers themselves.
 */
export function useProviderProblem(): Problem | null {
  const { state } = useCore();
  const [problem, setProblem] = useState<Problem | null>(null);
  const canAsk = chatAvailable(state);
  useEffect(() => {
    if (!isTauri() || !canAsk) return;
    let cancelled = false;
    void ipc
      .providersList()
      .then((list) => {
        if (cancelled) return;
        const chat = (list ?? []).filter((p) => p.id !== VOICE_ONLY);
        const fine = chat.length === 0 || chat.some((p) => p.usable);
        setProblem(fine ? null : { provider: chat.find((p) => p.paused)?.displayName ?? null });
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [state, canAsk]);
  return canAsk ? problem : null;
}

export function ProviderProblem({ problem }: { problem: Problem | null }) {
  const { t } = useI18n();
  if (!problem) return null;
  return (
    <div className="notice" role="status">
      <p>{problem.provider ? t("home.setup.paused", { provider: problem.provider }) : t("home.setup.unusable")}</p>
      <a href={hrefFor("settings", "models")}>{t("home.setup.fix")}</a>
    </div>
  );
}

/** What the resting orb says while HAMZA cannot answer; `undefined` when it can. */
export function useRestingLabel(problem: Problem | null): string | undefined {
  const { state } = useCore();
  const { t } = useI18n();
  if (state.kind === "loading") return t("core.connecting");
  if (state.kind === "not-connected") return t("core.notConnected");
  if (state.kind === "error") return t("core.error");
  if (!chatAvailable(state)) return t("orb.noModel");
  return problem ? t("orb.cannotAnswer") : undefined;
}
