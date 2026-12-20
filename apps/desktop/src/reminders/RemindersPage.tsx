import { Button, Card } from "@hamza/ui";
import { useCallback, useEffect, useId, useState, type FormEvent } from "react";
import type { ReminderRepeatView, ReminderView } from "@hamza/ipc-types";
import { CapabilityPanel } from "../components/CapabilityPanel";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { DESTINATIONS } from "../navigation";

const REPEATS: readonly ReminderRepeatView[] = ["once", "daily", "weekdays", "weekly"];

const pad = (n: number) => String(n).padStart(2, "0");

/** `YYYY-MM-DDTHH:MM` in local time, as `<input type="datetime-local">` uses. */
export function localInputValue(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** The next full hour from now (the form's default time). */
function nextHour(): string {
  const d = new Date();
  d.setMinutes(0, 0, 0);
  d.setHours(d.getHours() + 1);
  return localInputValue(d);
}

/** Tasks → Reminders: local reminders at a set time, once or repeating. They only notify. */
export function RemindersPage() {
  const { t, errorMessage, formatDate } = useI18n();
  const titleId = useId();
  const atId = useId();
  const repeatId = useId();
  const [list, setList] = useState<ReminderView[]>([]);
  const [title, setTitle] = useState("");
  const [at, setAt] = useState(nextHour);
  const [repeat, setRepeat] = useState<ReminderRepeatView>("once");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<number | null>(null);

  const load = useCallback(() => {
    if (!isTauri()) return;
    void ipc
      .remindersList()
      .then(setList)
      .catch((e: unknown) => setError(errorCode(e)));
  }, []);

  useEffect(load, [load]);
  // Fired reminders move on to their next time: refresh now and then while the page is open.
  useEffect(() => {
    if (!isTauri()) return;
    const timer = window.setInterval(load, 30_000);
    return () => window.clearInterval(timer);
  }, [load]);

  const run = (p: Promise<unknown>) => {
    setBusy(true);
    setError(null);
    void p
      .then(load)
      .catch((e: unknown) => setError(errorCode(e)))
      .finally(() => setBusy(false));
  };

  const add = (e: FormEvent) => {
    e.preventDefault();
    const when = new Date(at).getTime();
    if (!title.trim() || Number.isNaN(when)) return;
    run(
      ipc.reminderCreate({ title, at: Math.floor(when / 1000), repeat }).then(() => {
        setTitle("");
        setAt(nextHour());
        setRepeat("once");
      }),
    );
  };

  const when = (secs: number) =>
    formatDate(secs * 1000, { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

  return (
    <div className="stack">
      <p className="page__lead">{t("reminders.lead")}</p>
      {isTauri() && (
        <form className="provider__row" onSubmit={add} aria-label={t("reminders.formLabel")}>
          <label className="sr-only" htmlFor={titleId}>
            {t("reminders.titleLabel")}
          </label>
          <input
            id={titleId}
            type="text"
            className="memory__input"
            maxLength={200}
            autoComplete="off"
            placeholder={t("reminders.titlePlaceholder")}
            value={title}
            onChange={(e) => setTitle(e.target.value)}
          />
          <label className="sr-only" htmlFor={atId}>
            {t("reminders.atLabel")}
          </label>
          <input
            id={atId}
            type="datetime-local"
            className="memory__kind"
            value={at}
            onChange={(e) => setAt(e.target.value)}
          />
          <label className="sr-only" htmlFor={repeatId}>
            {t("reminders.repeatLabel")}
          </label>
          <select
            id={repeatId}
            className="memory__kind"
            value={repeat}
            onChange={(e) => setRepeat(e.target.value as ReminderRepeatView)}
          >
            {REPEATS.map((r) => (
              <option key={r} value={r}>
                {t(`reminders.repeat.${r}`)}
              </option>
            ))}
          </select>
          <Button type="submit" variant="primary" disabled={busy || !title.trim() || !at}>
            {t("reminders.add")}
          </Button>
        </form>
      )}
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
      {isTauri() && (
        <Card title={t("reminders.listTitle")} description={t("reminders.listHint")}>
          {list.length === 0 ? (
            <p className="provider__meta">{t("reminders.empty")}</p>
          ) : (
            <ul className="reminders" aria-label={t("reminders.listTitle")}>
              {list.map((r) => (
                <li key={r.id} className="reminder" data-paused={!r.enabled || undefined}>
                  <div className="reminder__main">
                    <span className="reminder__title">{r.title}</span>
                    <span className="provider__meta">
                      {r.nextAt === null
                        ? t("reminders.done")
                        : r.enabled
                          ? t("reminders.next", { when: when(r.nextAt) })
                          : t("reminders.paused")}
                      {" · "}
                      {t(`reminders.repeat.${r.repeat}`)}
                      {r.fromAssistant && ` · ${t("reminders.byHamza")}`}
                    </span>
                  </div>
                  <div className="provider__row">
                    {r.nextAt !== null && (
                      <Button
                        variant="ghost"
                        size="sm"
                        disabled={busy}
                        onClick={() => run(ipc.reminderSetEnabled(r.id, !r.enabled))}
                      >
                        {t(r.enabled ? "reminders.pause" : "reminders.resume")}
                      </Button>
                    )}
                    {confirmDelete === r.id ? (
                      <>
                        <Button
                          variant="secondary"
                          size="sm"
                          disabled={busy}
                          onClick={() => {
                            setConfirmDelete(null);
                            run(ipc.reminderDelete(r.id));
                          }}
                        >
                          {t("reminders.confirmDelete")}
                        </Button>
                        <Button variant="ghost" size="sm" onClick={() => setConfirmDelete(null)}>
                          {t("reminders.cancel")}
                        </Button>
                      </>
                    ) : (
                      <Button
                        variant="ghost"
                        size="sm"
                        disabled={busy}
                        aria-label={t("reminders.deleteLabel", { title: r.title })}
                        onClick={() => setConfirmDelete(r.id)}
                      >
                        {t("reminders.delete")}
                      </Button>
                    )}
                  </div>
                </li>
              ))}
            </ul>
          )}
        </Card>
      )}
      <p className="provider__meta">{t("reminders.askHint")}</p>
      <CapabilityPanel ids={DESTINATIONS.reminders.capabilities} />
    </div>
  );
}
