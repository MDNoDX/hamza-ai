import { Button } from "@hamza/ui";
import { useEffect, useId, useState } from "react";
import type { ActivityGroupView, ActivityItemView } from "@hamza/ipc-types";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc } from "../ipc";

const GROUPS: readonly ActivityGroupView[] = ["all", "mac", "studio", "voice", "memory"];
const PERIODS = ["today", "week", "all"] as const;
type Period = (typeof PERIODS)[number];

function since(period: Period, now: Date): number | null {
  if (period === "all") return null;
  const d = new Date(now);
  d.setHours(0, 0, 0, 0);
  if (period === "week") d.setDate(d.getDate() - 6);
  return Math.floor(d.getTime() / 1000);
}

/** Searchable history of audited actions, newest first, 50 at a time. */
export function ActivityHistory() {
  const { t, formatDate, capabilityTitle, errorMessage } = useI18n();
  const searchId = useId();
  const periodId = useId();
  const [group, setGroup] = useState<ActivityGroupView>("all");
  const [period, setPeriod] = useState<Period>("week");
  const [text, setText] = useState("");
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<ActivityItemView[] | null>(null);
  const [more, setMore] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Wait for a pause in typing before searching.
  useEffect(() => {
    const id = setTimeout(() => setQuery(text.trim()), 250);
    return () => clearTimeout(id);
  }, [text]);

  useEffect(() => {
    let live = true;
    setError(null);
    void ipc
      .activityList({ group, sinceTs: since(period, new Date()), text: query || null, beforeSeq: null })
      .then((page) => {
        if (!live) return;
        setItems(page.items);
        setMore(page.more);
      })
      .catch((e: unknown) => live && setError(errorCode(e)));
    return () => {
      live = false;
    };
  }, [group, period, query]);

  const loadMore = () => {
    const last = items?.at(-1);
    if (!last) return;
    void ipc
      .activityList({ group, sinceTs: since(period, new Date()), text: query || null, beforeSeq: last.seq })
      .then((page) => {
        setItems((prev) => [...(prev ?? []), ...page.items]);
        setMore(page.more);
      })
      .catch((e: unknown) => setError(errorCode(e)));
  };

  return (
    <div className="stack">
      <div className="provider__row" role="group" aria-label={t("history.groups")}>
        {GROUPS.map((g) => (
          <Button key={g} variant={g === group ? "primary" : "ghost"} size="sm" aria-pressed={g === group} onClick={() => setGroup(g)}>
            {t(`history.group.${g}`)}
          </Button>
        ))}
      </div>
      <div className="provider__row">
        <label className="sr-only" htmlFor={searchId}>
          {t("history.search")}
        </label>
        <input
          id={searchId}
          type="search"
          className="memory__input"
          placeholder={t("history.search")}
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
        <label className="sr-only" htmlFor={periodId}>
          {t("history.period")}
        </label>
        <select id={periodId} className="memory__kind" value={period} onChange={(e) => setPeriod(e.target.value as Period)}>
          {PERIODS.map((p) => (
            <option key={p} value={p}>
              {t(`history.periods.${p}`)}
            </option>
          ))}
        </select>
      </div>
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
      {items && items.length === 0 && <p className="provider__meta">{t("history.empty")}</p>}
      {items && items.length > 0 && (
        <ul className="providers" aria-label={t("history.listLabel")}>
          {items.map((i) => {
            const date = new Date(i.ts * 1000);
            return (
              <li key={i.seq} className="provider">
                <div className="audit-row__text">
                  <p className="audit-row__main">
                    <span className="provider__name">{capabilityTitle(i.capability, i.capability)}</span>
                    <span className="audit-row__outcome" data-raw>
                      {i.outcome}
                    </span>
                  </p>
                  {i.targets.length > 0 && (
                    <p className="provider__meta memory__text" data-raw>
                      {i.targets.slice(0, 3).join(" · ")}
                      {i.targets.length > 3 && ` +${i.targets.length - 3}`}
                    </p>
                  )}
                  <p className="audit-row__meta">
                    <time dateTime={date.toISOString()}>{formatDate(date)}</time>
                    <span aria-hidden="true">·</span>
                    <span>{t("audit.decision", { decision: i.decision })}</span>
                    <span aria-hidden="true">·</span>
                    <span>#{i.seq}</span>
                  </p>
                </div>
              </li>
            );
          })}
        </ul>
      )}
      {more && (
        <div className="provider__row">
          <Button variant="ghost" onClick={loadMore}>
            {t("history.more")}
          </Button>
        </div>
      )}
    </div>
  );
}
