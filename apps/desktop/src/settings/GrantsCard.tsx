import { Button, Card, EmptyState, Skeleton } from "@hamza/ui";
import { useCallback, useEffect, useState } from "react";
import type { GrantView } from "@hamza/ipc-types";
import { errorCode } from "../core";
import { useI18n, type MessageKey } from "../i18n";
import { ipc, isTauri } from "../ipc";

type Load = { kind: "loading" } | { kind: "unavailable" } | { kind: "error"; code: string } | { kind: "ready"; list: GrantView[] };

function riskKey(risk: string): MessageKey {
  if (risk === "READ_ONLY") return "risk.READ_ONLY";
  if (risk === "LOW") return "risk.LOW";
  return "risk.MODIFYING";
}

/** Persistent permissions from the core's grant store; revoking is audited by the core. */
export function GrantsCard() {
  const { t, errorMessage } = useI18n();
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(() => {
    if (!isTauri()) {
      setLoad({ kind: "unavailable" });
      return;
    }
    void ipc
      .grantsList()
      .then((list) => setLoad({ kind: "ready", list }))
      .catch((e: unknown) => setLoad({ kind: "error", code: errorCode(e) }));
  }, []);
  useEffect(refresh, [refresh]);

  const revoke = (id: number) => {
    setError(null);
    ipc
      .grantRevoke(id)
      .then(refresh)
      .catch((e: unknown) => setError(errorCode(e)));
  };

  return (
    <Card title={t("grants.title")} description={t("grants.description")} busy={load.kind === "loading"} className="settings__wide">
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
      {load.kind === "ready" && load.list.length === 0 && (
        <EmptyState title={t("grants.emptyTitle")}>
          <p>{t("grants.emptyBody")}</p>
        </EmptyState>
      )}
      {load.kind === "ready" && load.list.length > 0 && (
        <ul className="providers" aria-label={t("grants.listLabel")}>
          {load.list.map((g) => (
            <GrantRow key={g.id} grant={g} onRevoke={() => revoke(g.id)} />
          ))}
        </ul>
      )}
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
    </Card>
  );
}

export function GrantRow({ grant: g, onRevoke }: { grant: GrantView; onRevoke: () => void }) {
  const i18n = useI18n();
  const { t } = i18n;
  const title = i18n.toolTitle(g.capability.replace(/\./g, "_"), g.capability);
  const scope =
    g.scopeKind === "any" ? t("grants.scopeAny") : t("grants.scopeLimited", { scope: g.scopeValue ?? "" });
  return (
    <li className="provider">
      <div className="provider__head">
        <div>
          <p className="provider__name">{title}</p>
          <p className="provider__meta">
            {scope} · {t(riskKey(g.maxRisk))}
          </p>
          <p className="provider__meta">
            {t("grants.created", { date: i18n.formatDate(g.createdAt * 1000) })}
            {" · "}
            {g.expiresAt === null
              ? t("grants.noExpiry")
              : t("grants.expires", { date: i18n.formatDate(g.expiresAt * 1000) })}
          </p>
        </div>
        <Button variant="ghost" size="sm" onClick={onRevoke}>
          {t("grants.revoke")}
        </Button>
      </div>
    </li>
  );
}
