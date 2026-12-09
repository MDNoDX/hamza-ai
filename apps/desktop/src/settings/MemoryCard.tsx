import { Button, Card, EmptyState, Skeleton } from "@hamza/ui";
import { useCallback, useEffect, useId, useState, type FormEvent } from "react";
import { errorCode } from "../core";
import { useI18n, type MessageKey } from "../i18n";
import { ipc, isTauri, type MemoryKindView, type MemoryOverviewView, type MemoryView } from "../ipc";

type Load =
  | { kind: "loading" }
  | { kind: "unavailable" }
  | { kind: "error"; code: string }
  | { kind: "ready"; data: MemoryOverviewView };

const KINDS: MemoryKindView[] = ["preference", "fact", "project", "convention"];
const MAX_CHARS = 500;
const kindKey = (k: MemoryKindView): MessageKey => `memory.kind.${k}`;

/**
 * What HAMZA remembers (`memory.manage`): the core stores it in SQLite on this Mac and gives
 * approved memories to the model as background. Every change is audited by the core (never the
 * text). Passwords, keys and card numbers are refused by the core.
 */
export function MemoryCard() {
  const { t, errorMessage } = useI18n();
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [query, setQuery] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [exported, setExported] = useState<string | null>(null);

  const refresh = useCallback((q: string) => {
    if (!isTauri()) {
      setLoad({ kind: "unavailable" });
      return;
    }
    void ipc
      .memoryOverview(q.trim() || null)
      .then((data) => setLoad({ kind: "ready", data }))
      .catch((e: unknown) => setLoad({ kind: "error", code: errorCode(e) }));
  }, []);
  useEffect(() => refresh(query), [refresh, query]);

  const act = (p: Promise<unknown>) => {
    setError(null);
    p.then(() => refresh(query)).catch((e: unknown) => setError(errorCode(e)));
  };

  const setOptions = (enabled: boolean, cloud: boolean) => {
    setError(null);
    ipc
      .memorySetOptions(enabled, cloud)
      .then(() => refresh(query))
      .catch((e: unknown) => setError(errorCode(e)));
  };

  const exportAll = () => {
    setError(null);
    setExported(null);
    ipc
      .memoryExport()
      .then(setExported)
      .catch((e: unknown) => setError(errorCode(e)));
  };

  const data = load.kind === "ready" ? load.data : null;

  return (
    <Card
      title={t("memory.title")}
      description={t("memory.description")}
      busy={load.kind === "loading"}
      className="settings__wide"
      aside={
        data && data.items.length > 0 ? (
          <Button variant="ghost" size="sm" onClick={exportAll}>
            {t("memory.export")}
          </Button>
        ) : undefined
      }
    >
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
      {data && (
        <div className="memory">
          <fieldset className="voice-opts">
            <legend className="sr-only">{t("memory.optionsLabel")}</legend>
            <label className="voice-opt">
              <input type="checkbox" checked={data.enabled} onChange={(e) => setOptions(e.target.checked, data.cloud)} />
              <span className="voice-opt__title">{t("memory.enabled")}</span>
              <span className="voice-opt__note">{t("memory.enabledNote")}</span>
            </label>
            <label className="voice-opt">
              <input
                type="checkbox"
                checked={data.cloud}
                disabled={!data.enabled}
                onChange={(e) => setOptions(data.enabled, e.target.checked)}
              />
              <span className="voice-opt__title">{t("memory.cloud")}</span>
              <span className={data.cloud ? "voice-opt__warn" : "voice-opt__note"}>
                {t(data.cloud ? "memory.cloudOnNote" : "memory.cloudOffNote")}
              </span>
            </label>
          </fieldset>

          <MemoryForm submitLabel="memory.add" onSave={(kind, text) => ipc.memorySave({ id: null, kind, text })} onDone={() => refresh(query)} />

          <div className="provider__row">
            <label className="sr-only" htmlFor="memory-search">
              {t("memory.search")}
            </label>
            <input
              id="memory-search"
              type="search"
              className="memory__input"
              placeholder={t("memory.search")}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>

          {data.items.length === 0 ? (
            <EmptyState title={t(query.trim() ? "memory.noMatchTitle" : "memory.emptyTitle")}>
              <p>{t(query.trim() ? "memory.noMatchBody" : "memory.emptyBody")}</p>
            </EmptyState>
          ) : (
            <ul className="providers" aria-label={t("memory.listLabel")}>
              {data.items.map((m) => (
                <MemoryRow
                  key={m.id}
                  memory={m}
                  onSave={(kind, text) => ipc.memorySave({ id: m.id, kind, text })}
                  onDone={() => refresh(query)}
                  onDelete={() => act(ipc.memoryDelete(m.id))}
                />
              ))}
            </ul>
          )}
        </div>
      )}
      {exported && (
        <p className="provider__result" role="status">
          {t("memory.exported", { path: exported })}
        </p>
      )}
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
    </Card>
  );
}

/** Kind + text, saved through the core (which refuses secrets with `memory_sensitive`). */
function MemoryForm({
  initial,
  submitLabel,
  onSave,
  onDone,
  onCancel,
}: {
  initial?: MemoryView;
  submitLabel: MessageKey;
  onSave: (kind: MemoryKindView, text: string) => Promise<unknown>;
  onDone: () => void;
  onCancel?: () => void;
}) {
  const { t, errorMessage } = useI18n();
  const id = useId();
  const [kind, setKind] = useState<MemoryKindView>(initial?.kind ?? "preference");
  const [text, setText] = useState(initial?.text ?? "");
  const [error, setError] = useState<string | null>(null);

  const submit = (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    onSave(kind, text)
      .then(() => {
        if (!initial) setText("");
        onDone();
      })
      .catch((err: unknown) => setError(errorCode(err)));
  };

  return (
    <form className="provider__row" onSubmit={submit}>
      <label className="sr-only" htmlFor={`${id}-kind`}>
        {t("memory.kindLabel")}
      </label>
      <select id={`${id}-kind`} className="memory__kind" value={kind} onChange={(e) => setKind(e.target.value as MemoryKindView)}>
        {KINDS.map((k) => (
          <option key={k} value={k}>
            {t(kindKey(k))}
          </option>
        ))}
      </select>
      <label className="sr-only" htmlFor={`${id}-text`}>
        {t("memory.textLabel")}
      </label>
      <input
        id={`${id}-text`}
        type="text"
        className="memory__input"
        maxLength={MAX_CHARS}
        placeholder={t("memory.placeholder")}
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
      <Button type="submit" variant="primary" size="sm" disabled={!text.trim()}>
        {t(submitLabel)}
      </Button>
      {onCancel && (
        <Button variant="ghost" size="sm" onClick={onCancel}>
          {t("memory.cancel")}
        </Button>
      )}
      {error && (
        <p className="provider__result memory__error" role="alert">
          {errorMessage(error)}
        </p>
      )}
    </form>
  );
}

function MemoryRow({
  memory: m,
  onSave,
  onDone,
  onDelete,
}: {
  memory: MemoryView;
  onSave: (kind: MemoryKindView, text: string) => Promise<unknown>;
  onDone: () => void;
  onDelete: () => void;
}) {
  const i18n = useI18n();
  const { t } = i18n;
  const [editing, setEditing] = useState(false);
  const [confirming, setConfirming] = useState(false);

  if (editing) {
    return (
      <li className="provider">
        <MemoryForm
          initial={m}
          submitLabel={m.approved ? "memory.save" : "memory.approve"}
          onSave={onSave}
          onDone={() => {
            setEditing(false);
            onDone();
          }}
          onCancel={() => setEditing(false)}
        />
      </li>
    );
  }

  return (
    <li className="provider">
      <div className="provider__head">
        <div>
          <p className="provider__name memory__text">{m.text}</p>
          <p className="provider__meta">
            {t(kindKey(m.kind))}
            {" · "}
            {t(m.fromAssistant ? "memory.byHamza" : "memory.byYou")}
            {!m.approved && (
              <>
                {" · "}
                <span className="voice-opt__warn">{t("memory.pending")}</span>
              </>
            )}
            {" · "}
            {i18n.formatDate(m.updatedAt * 1000)}
          </p>
        </div>
        <div className="provider__row">
          {!m.approved && (
            <Button variant="primary" size="sm" onClick={() => void onSave(m.kind, m.text).then(onDone, onDone)}>
              {t("memory.approve")}
            </Button>
          )}
          <Button variant="ghost" size="sm" onClick={() => setEditing(true)}>
            {t("memory.edit")}
          </Button>
          {confirming ? (
            <>
              <Button variant="ghost" size="sm" onClick={onDelete}>
                {t("memory.confirmDelete")}
              </Button>
              <Button variant="ghost" size="sm" onClick={() => setConfirming(false)}>
                {t("memory.cancel")}
              </Button>
            </>
          ) : (
            <Button variant="ghost" size="sm" onClick={() => setConfirming(true)}>
              {t("memory.delete")}
            </Button>
          )}
        </div>
      </div>
    </li>
  );
}
