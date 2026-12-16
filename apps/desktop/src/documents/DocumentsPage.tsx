import { Button, Card } from "@hamza/ui";
import { useState } from "react";
import type { DocumentView } from "@hamza/ipc-types";
import { setAskDraft } from "../ask/handoff";
import { CapabilityPanel } from "../components/CapabilityPanel";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { DESTINATIONS } from "../navigation";
import { hrefFor } from "../router";

const KINDS = ["pdf", "rich", "sheet", "slides", "text"] as const;
type Kind = (typeof KINDS)[number];
const isKind = (k: string): k is Kind => (KINDS as readonly string[]).includes(k);

/** Studio → Documents: open a PDF, Word/RTF/ODT/HTML, Excel, PowerPoint or text file, read its text, and hand a
 * "summarize this" request to Ask (the owner sends it; the agent reads the file through the
 * policy gate with `document_read`). */
export function DocumentsPage() {
  const { t, errorMessage, formatNumber } = useI18n();
  const [doc, setDoc] = useState<DocumentView | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const pick = () => {
    setBusy(true);
    setError(null);
    void ipc
      .documentPick(t("documents.pickMessage"))
      .then((d) => {
        if (d) setDoc(d);
      })
      .catch((e: unknown) => setError(errorCode(e)))
      .finally(() => setBusy(false));
  };

  const ask = (d: DocumentView) => {
    setAskDraft(t("documents.askText", { name: d.name, path: d.path }));
    window.location.hash = hrefFor("ask");
  };

  const reveal = () => {
    setError(null);
    void ipc.documentsReveal().catch((e: unknown) => setError(errorCode(e)));
  };

  const kind = doc && isKind(doc.kind) ? t(`documents.kind.${doc.kind}`) : "";

  return (
    <div className="stack">
      <p className="page__lead">{t("documents.lead")}</p>
      {isTauri() && (
        <div className="provider__row">
          <Button variant="primary" onClick={pick} disabled={busy}>
            {t(doc ? "documents.pickOther" : "documents.pick")}
          </Button>
          {doc && (
            <Button variant="secondary" onClick={() => ask(doc)} disabled={busy}>
              {t("documents.ask")}
            </Button>
          )}
          {busy && (
            <span className="provider__meta" role="status">
              {t("documents.reading")}
            </span>
          )}
        </div>
      )}
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
      {doc && (
        <Card
          title={doc.name}
          description={
            doc.pages !== null
              ? t(
                  doc.kind === "sheet"
                    ? "documents.summarySheets"
                    : doc.kind === "slides"
                      ? "documents.summarySlides"
                      : "documents.summaryPages",
                  { kind, pages: formatNumber(doc.pages), chars: formatNumber(doc.chars) },
                )
              : t("documents.summary", { kind, chars: formatNumber(doc.chars) })
          }
        >
          {doc.truncated && <p className="provider__meta voice-opt__warn">{t("documents.truncated")}</p>}
          {doc.text ? (
            <pre className="doc-text" tabIndex={0} aria-label={t("documents.textLabel")}>
              {doc.text}
            </pre>
          ) : (
            <p className="provider__meta">{t("documents.empty")}</p>
          )}
        </Card>
      )}
      <p className="provider__meta">{t("documents.createHint")}</p>
      {isTauri() && (
        <div className="provider__row">
          <Button variant="ghost" size="sm" onClick={reveal}>
            {t("documents.created")}
          </Button>
        </div>
      )}
      <CapabilityPanel ids={DESTINATIONS.documents.capabilities} />
    </div>
  );
}
