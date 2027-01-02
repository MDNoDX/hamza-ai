import { Button, Card, EmptyState, Skeleton, StatusBadge, type StatusTone } from "@hamza/ui";
import { useCallback, useEffect, useId, useState, type FormEvent } from "react";
import type { ProviderTestResult, ProviderView, RoutingView } from "@hamza/ipc-types";
import { errorCode, useCoreActions } from "../core";
import { useI18n, type I18n, type MessageKey } from "../i18n";
import { ipc, isTauri } from "../ipc";

const MICROS = 1_000_000;

export function formatUsd(micros: number, i18n: I18n): string {
  return i18n.formatNumber(micros / MICROS, { style: "currency", currency: "USD", maximumFractionDigits: 4 });
}

type Load = { kind: "loading" } | { kind: "unavailable" } | { kind: "error"; code: string } | { kind: "ready"; list: ProviderView[] };

/** Provider status as one badge, from what the core reports (never assumed). */
export function providerStatus(p: ProviderView, i18n: I18n): { tone: StatusTone; label: string } {
  const { t } = i18n;
  if (!p.enabled) return { tone: "neutral", label: t("providers.state.disabled") };
  if (p.budgetState === "exceeded") return { tone: "blocked", label: t("providers.state.budget") };
  if (p.paused) return { tone: "blocked", label: t("providers.state.paused") };
  if (p.locality === "local") {
    if (p.reachable !== true) return { tone: "missing", label: t("providers.state.notRunning") };
    return p.usable
      ? { tone: "available", label: t("providers.state.ready") }
      : { tone: "missing", label: t("providers.state.noModel") };
  }
  if (p.requiresKey && !p.keyPresent) return { tone: "missing", label: t("providers.state.noKey") };
  return { tone: "available", label: t("providers.state.ready") };
}

export function ProvidersCard() {
  const { t } = useI18n();
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const refresh = useCallback(() => {
    if (!isTauri()) {
      setLoad({ kind: "unavailable" });
      return;
    }
    void ipc
      .providersList()
      .then((list) => setLoad({ kind: "ready", list }))
      .catch((e: unknown) => setLoad({ kind: "error", code: errorCode(e) }));
  }, []);
  useEffect(refresh, [refresh]);
  const { refresh: refreshCore } = useCoreActions();
  const changed = useCallback(() => {
    refresh();
    void refreshCore?.(); // a new key can open the chat, a removed one closes it
  }, [refresh, refreshCore]);

  return (
    <Card
      title={t("providers.title")}
      description={t("providers.description")}
      busy={load.kind === "loading"}
      className="settings__wide"
    >
      {load.kind === "loading" && <Skeleton lines={4} />}
      {load.kind === "unavailable" && (
        <EmptyState title={t("providers.unavailableTitle")}>
          <p>{t("providers.unavailableBody")}</p>
        </EmptyState>
      )}
      {load.kind === "error" && <ErrorLine code={load.code} />}
      {load.kind === "ready" && <FreeOnlyToggle />}
      {load.kind === "ready" && (
        <ul className="providers" aria-label={t("providers.listLabel")}>
          {load.list.map((p) => (
            <ProviderRow key={p.id} provider={p} onChanged={changed} />
          ))}
        </ul>
      )}
    </Card>
  );
}

/** "Free models only" router option, as the core reports it. */
function FreeOnlyToggle() {
  const { t } = useI18n();
  const id = useId();
  const [routing, setRouting] = useState<RoutingView | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    void ipc
      .routingOptions()
      .then(setRouting)
      .catch((e: unknown) => setError(errorCode(e)));
  }, []);
  if (error) return <ErrorLine code={error} />;
  if (!routing) return null;
  return (
    <div className="providers__routing">
      <label htmlFor={id} className="providers__toggle">
        <input
          id={id}
          type="checkbox"
          checked={routing.freeOnly}
          onChange={(e) => {
            setError(null);
            void ipc
              .routingSetFreeOnly(e.target.checked)
              .then(setRouting)
              .catch((err: unknown) => setError(errorCode(err)));
          }}
        />
        {t("providers.freeOnly")}
      </label>
      <p className="provider__meta">{t("providers.freeOnlyHint")}</p>
    </div>
  );
}

function ErrorLine({ code }: { code: string }) {
  const { errorMessage } = useI18n();
  return (
    <p className="provider__result" role="alert">
      {errorMessage(code)}
    </p>
  );
}

function freeLabel(kind: string): MessageKey {
  if (kind === "monthly_credits") return "providers.free.monthly_credits";
  if (kind === "trial") return "providers.free.trial";
  return "providers.free.rate_limited";
}

function ProviderRow({ provider: p, onChanged }: { provider: ProviderView; onChanged: () => void }) {
  const i18n = useI18n();
  const { t, plural } = i18n;
  const status = providerStatus(p, i18n);
  const [error, setError] = useState<string | null>(null);
  const [test, setTest] = useState<ProviderTestResult | "running" | null>(null);
  const [saved, setSaved] = useState(false);
  const act = (work: Promise<unknown>, savedKey = false) => {
    setError(null);
    setTest(null);
    setSaved(false);
    work
      .then(() => {
        setSaved(savedKey);
        onChanged();
      })
      .catch((e: unknown) => setError(errorCode(e)));
  };
  // Nothing to switch or limit before there is a key.
  const connected = !p.requiresKey || p.keyPresent;
  const installed = p.models.filter((m) => m.installed);

  return (
    <li className="provider">
      <div className="provider__head">
        <div>
          <p className="provider__name">{p.displayName}</p>
          <p className="provider__meta">
            {p.locality === "local" ? t("providers.local") : t("providers.cloud")}
            {p.locality === "local" && installed.length > 0 && <> · {installed.map((m) => m.id).join(", ")}</>}
            {p.locality === "cloud" && <> · {plural("providers.models", p.models.length)}</>}
            {!p.baseUrlVerified && <> · {t("providers.unverifiedUrl")}</>}
            {p.custom && <> · {t("providers.custom")}</>}
          </p>
        </div>
        <div className="provider__badges">
          {p.freeTier && <StatusBadge tone="neutral" label={t(freeLabel(p.freeTier.kind))} />}
          <StatusBadge tone={status.tone} label={status.label} />
        </div>
      </div>

      {p.paused && (
        <p className="provider__warn" role="status">
          {t("providers.pausedHint")}
        </p>
      )}
      {p.freeTier && (
        <div className="provider__free">
          <p className="provider__meta">
            {i18n.rich("providers.freeLimits", {
              date: p.freeTier.asOf,
              limits: (
                <span data-raw lang="en">
                  {p.freeTier.limits}
                </span>
              ),
            })}
          </p>
          {p.freeTier.mayTrainOnData === true && <p className="provider__warn">{t("providers.freeTrains")}</p>}
        </div>
      )}

      {p.requiresKey && !p.keyPresent && p.keyUrl && (
        <div className="provider__row">
          <Button size="sm" onClick={() => act(ipc.providerOpenKeyPage(p.id))}>
            {t("providers.getKey")}
          </Button>
          <span className="provider__meta">{t("providers.getKeyHint")}</span>
        </div>
      )}

      {p.requiresKey && (
        <KeyRow
          provider={p}
          onSave={(key) => act(ipc.providerSetKey(p.id, key), true)}
          onRemove={() => act(ipc.providerRemoveKey(p.id))}
        />
      )}

      {(connected || !p.enabled) && (
        <div className="provider__row">
          <label className="chat-toolbar__check">
            <input type="checkbox" checked={p.enabled} onChange={(e) => act(ipc.providerSetEnabled(p.id, e.target.checked))} />
            <span>{t("providers.enabled")}</span>
          </label>
          {(p.locality === "local" || p.keyPresent) && (
            <Button
              variant="ghost"
              size="sm"
              disabled={test === "running"}
              onClick={() => {
                setTest("running");
                void ipc
                  .providerTest(p.id)
                  .then(setTest)
                  .catch((e: unknown) => setTest({ ok: false, modelCount: 0, errorCode: errorCode(e) }));
              }}
            >
              {t("providers.test")}
            </Button>
          )}
        </div>
      )}
      {saved && p.keyPresent && test === null && (
        <p className="provider__result" role="status">
          {t("providers.savedHint")}
        </p>
      )}
      {test !== null && (
        <p className="provider__result" role="status">
          {test === "running"
            ? t("providers.testing")
            : test.ok
              ? plural("providers.testOk", test.modelCount)
              : t("providers.testFailed", { error: i18n.errorMessage(test.errorCode ?? "unknown") })}
        </p>
      )}

      {p.locality === "cloud" && (connected || p.monthlyBudgetUsdMicros !== null) && (
        <BudgetRow provider={p} onSave={(v) => act(ipc.providerSetBudget(p.id, v))} />
      )}
      {error && <ErrorLine code={error} />}
    </li>
  );
}

function KeyRow({
  provider: p,
  onSave,
  onRemove,
}: {
  provider: ProviderView;
  onSave: (key: string) => void;
  onRemove: () => void;
}) {
  const { t } = useI18n();
  const id = useId();
  const [editing, setEditing] = useState(false);
  const [key, setKey] = useState("");
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!key.trim()) return;
    onSave(key);
    // Never keep the key in the UI once it is handed to the core.
    setKey("");
    setEditing(false);
  };
  if (p.keyPresent && !editing) {
    return (
      <div className="provider__row">
        <span className="provider__meta">{t("providers.keyStored")}</span>
        <Button variant="ghost" size="sm" onClick={() => setEditing(true)}>
          {t("providers.replaceKey")}
        </Button>
        <Button variant="ghost" size="sm" onClick={onRemove}>
          {t("providers.removeKey")}
        </Button>
      </div>
    );
  }
  return (
    <form className="provider__row" onSubmit={submit}>
      <label className="sr-only" htmlFor={id}>
        {t("providers.keyLabel", { provider: p.displayName })}
      </label>
      <input
        id={id}
        type="password"
        autoComplete="off"
        spellCheck={false}
        placeholder={t("providers.keyPlaceholder")}
        value={key}
        onChange={(e) => setKey(e.target.value)}
      />
      <Button type="submit" variant="primary" size="sm" disabled={!key.trim()}>
        {t("providers.saveKey")}
      </Button>
      {editing && (
        <Button variant="ghost" size="sm" onClick={() => setEditing(false)}>
          {t("providers.cancel")}
        </Button>
      )}
    </form>
  );
}

function BudgetRow({ provider: p, onSave }: { provider: ProviderView; onSave: (micros: number | null) => void }) {
  const i18n = useI18n();
  const { t, plural } = i18n;
  const id = useId();
  const [value, setValue] = useState(p.monthlyBudgetUsdMicros === null ? "" : String(p.monthlyBudgetUsdMicros / MICROS));
  const parsed = value.trim() === "" ? null : Number(value);
  const valid = parsed === null || (Number.isFinite(parsed) && parsed >= 0 && parsed <= 100_000);
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!valid) return;
    onSave(parsed === null ? null : Math.round(parsed * MICROS));
  };
  return (
    <form className="provider__row" onSubmit={submit}>
      <label htmlFor={id} className="provider__meta">
        {t("providers.budgetLabel")}
      </label>
      <input
        id={id}
        type="number"
        min={0}
        step="0.01"
        inputMode="decimal"
        placeholder={t("providers.budgetNone")}
        value={value}
        onChange={(e) => setValue(e.target.value)}
        aria-invalid={!valid || undefined}
      />
      <Button type="submit" variant="ghost" size="sm" disabled={!valid}>
        {t("providers.saveBudget")}
      </Button>
      <span className="provider__meta">
        {t("providers.spent", { amount: formatUsd(p.monthSpendUsdMicros, i18n) })}
        {p.monthUnknownCostRequests > 0 && <> · {plural("providers.unknownCost", p.monthUnknownCostRequests)}</>}
      </span>
      {p.monthlyBudgetUsdMicros !== null && p.models.some((m) => m.inputPrice === null || m.outputPrice === null) && (
        <span className="provider__meta">{t("providers.unpricedSkipped")}</span>
      )}
    </form>
  );
}
