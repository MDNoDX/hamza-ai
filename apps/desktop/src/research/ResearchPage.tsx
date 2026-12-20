import { Button, Card } from "@hamza/ui";
import { useId, useState, type FormEvent } from "react";
import type { WebPageView, WebSearchStatusView, WebSearchView } from "@hamza/ipc-types";
import { setAskDraft } from "../ask/handoff";
import { CapabilityPanel } from "../components/CapabilityPanel";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { DESTINATIONS } from "../navigation";
import { hrefFor } from "../router";
import { SearchKeyCard } from "../settings/SearchKeyCard";

/** Links listed under a page (the agent sees more). */
const LINKS_SHOWN = 20;

/** Ask → Research: search the web (Brave, the owner's key), open one public web page, read its
 * text and links, and hand a "summarize with sources" request to Ask (the owner sends it; the
 * agent searches and reads through the policy gate with `web_search` / `web_fetch`). Links and
 * results are never followed by the webview: a click reads them here. */
export function ResearchPage() {
  const { t, errorMessage, formatNumber } = useI18n();
  const id = useId();
  const [url, setUrl] = useState("");
  const [page, setPage] = useState<WebPageView | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const searchId = useId();
  const [search, setSearch] = useState<WebSearchStatusView | null>(null);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<WebSearchView | null>(null);

  const runSearch = (e: FormEvent) => {
    e.preventDefault();
    const q = query.trim();
    if (!q) return;
    setBusy(true);
    setError(null);
    void ipc
      .webSearch(q)
      .then((r) => {
        setResults(r);
        setSearch((s) => (s ? { ...s, used: r.used, limit: r.limit } : s));
      })
      .catch((err: unknown) => setError(errorCode(err)))
      .finally(() => setBusy(false));
  };

  const askSearch = (r: WebSearchView) => {
    setAskDraft(t("research.askSearchText", { query: r.query }));
    window.location.hash = hrefFor("ask");
  };

  const open = (target: string) => {
    const address = target.trim();
    if (!address) return;
    setUrl(address);
    setBusy(true);
    setError(null);
    void ipc
      .webOpen(address)
      .then(setPage)
      .catch((e: unknown) => {
        // The old page must not look like the answer to the new address.
        setPage(null);
        setError(errorCode(e));
      })
      .finally(() => setBusy(false));
  };

  const submit = (e: FormEvent) => {
    e.preventDefault();
    open(url);
  };

  const ask = (p: WebPageView) => {
    setAskDraft(t("research.askText", { url: p.finalUrl }));
    window.location.hash = hrefFor("ask");
  };

  return (
    <div className="stack">
      <p className="page__lead">{t("research.lead")}</p>
      {isTauri() && search?.keySaved && (
        <form className="provider__row" onSubmit={runSearch} role="search">
          <label className="sr-only" htmlFor={searchId}>
            {t("research.searchLabel")}
          </label>
          <input
            id={searchId}
            type="search"
            autoComplete="off"
            placeholder={t("research.searchPlaceholder")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <Button type="submit" variant="primary" disabled={busy || !query.trim()}>
            {t("research.search")}
          </Button>
          {results && (
            <Button variant="secondary" onClick={() => askSearch(results)} disabled={busy}>
              {t("research.ask")}
            </Button>
          )}
          <span className="provider__meta">
            {t("searchKey.usage", { used: formatNumber(search.used), limit: formatNumber(search.limit) })}
          </span>
        </form>
      )}
      {results && (
        <section aria-label={t("research.results", { query: results.query })}>
          <h3 className="provider__meta">{t("research.results", { query: results.query })}</h3>
          {results.hits.length === 0 ? (
            <p className="provider__meta">{t("research.noResults")}</p>
          ) : (
            <ul className="web-links">
              {results.hits.map((h) => (
                <li key={h.url}>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => open(h.url)}
                    disabled={busy}
                    aria-label={t("research.openLink", { url: h.url })}
                  >
                    {h.title || h.url}
                  </Button>
                  <span className="provider__meta">
                    {h.url}
                    {h.age ? ` · ${h.age}` : ""}
                  </span>
                  {h.snippet && <span className="web-links__snippet">{h.snippet}</span>}
                </li>
              ))}
            </ul>
          )}
        </section>
      )}
      {isTauri() && (
        <form className="provider__row" onSubmit={submit}>
          <label className="sr-only" htmlFor={id}>
            {t("research.urlLabel")}
          </label>
          <input
            id={id}
            type="url"
            inputMode="url"
            autoComplete="off"
            spellCheck={false}
            placeholder={t("research.placeholder")}
            value={url}
            onChange={(e) => setUrl(e.target.value)}
          />
          <Button type="submit" variant="primary" disabled={busy || !url.trim()}>
            {t("research.open")}
          </Button>
          {page && (
            <Button variant="secondary" onClick={() => ask(page)} disabled={busy}>
              {t("research.ask")}
            </Button>
          )}
          {busy && (
            <span className="provider__meta" role="status">
              {t("research.reading")}
            </span>
          )}
        </form>
      )}
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
      {page && (
        <Card
          title={page.title || page.finalUrl}
          description={t("research.summary", { chars: formatNumber(page.chars), url: page.finalUrl })}
        >
          {page.finalUrl !== page.url && (
            <p className="provider__meta">{t("research.redirected", { url: page.finalUrl })}</p>
          )}
          {page.truncated && <p className="provider__meta voice-opt__warn">{t("research.truncated")}</p>}
          {page.text ? (
            <pre className="doc-text" tabIndex={0} aria-label={t("research.textLabel")}>
              {page.text}
            </pre>
          ) : (
            <p className="provider__meta">{t("research.empty")}</p>
          )}
          {page.links.length > 0 && (
            <section aria-label={t("research.links")}>
              <h3 className="provider__meta">{t("research.links")}</h3>
              <ul className="web-links">
                {page.links.slice(0, LINKS_SHOWN).map((l) => (
                  <li key={l.url}>
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => open(l.url)}
                      disabled={busy}
                      aria-label={t("research.openLink", { url: l.url })}
                    >
                      {l.text || l.url}
                    </Button>
                    <span className="provider__meta">{l.url}</span>
                  </li>
                ))}
              </ul>
            </section>
          )}
        </Card>
      )}
      {search && !search.keySaved && <p className="provider__meta">{t("research.searchNote")}</p>}
      <SearchKeyCard onChange={setSearch} />
      <CapabilityPanel ids={DESTINATIONS.research.capabilities} />
    </div>
  );
}
