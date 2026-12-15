import { Button, Card } from "@hamza/ui";
import { useState } from "react";
import type { DuplicateGroupView, FileEntryView, FileReportView } from "@hamza/ipc-types";
import { CapabilityPanel } from "../components/CapabilityPanel";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { DESTINATIONS } from "../navigation";
import { useSize } from "../storage/StoragePage";

const baseName = (path: string) => path.slice(path.lastIndexOf("/") + 1) || path;

/** Folder of `path` relative to the scanned root ("" when it is the root itself). */
function folderOf(path: string, root: string): string {
  const dir = path.slice(0, Math.max(path.lastIndexOf("/"), 0));
  const prefix = root.endsWith("/") ? root : `${root}/`;
  if (dir === root) return "";
  return dir.startsWith(prefix) ? dir.slice(prefix.length) : dir;
}

/** The report after `removed` went to the Trash: out of its group (a group of one is gone) and
 * out of the largest list; the totals shrink with it. */
function withoutFile(report: FileReportView, hash: string, removed: FileEntryView): FileReportView {
  return {
    ...report,
    files: Math.max(0, report.files - 1),
    bytes: Math.max(0, report.bytes - removed.bytes),
    largest: report.largest.filter((f) => f.path !== removed.path),
    duplicates: report.duplicates
      .map((g) => (g.hash === hash ? { ...g, files: g.files.filter((f) => f.path !== removed.path) } : g))
      .filter((g) => g.files.length > 1),
  };
}

/** Mac → Files: pick a folder, see its biggest files and exact duplicates, move a duplicate
 * copy to the Trash (one per click, after confirming; the core re-hashes both copies first). */
export function FilesPage() {
  const { t, errorMessage } = useI18n();
  const size = useSize();
  const [report, setReport] = useState<FileReportView | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [moved, setMoved] = useState<string | null>(null);

  const load = (request: () => Promise<FileReportView | null>) => {
    setBusy(true);
    setError(null);
    setMoved(null);
    void request()
      .then((r) => {
        if (r) setReport(r);
      })
      .catch((e: unknown) => setError(errorCode(e)))
      .finally(() => setBusy(false));
  };

  const trash = (group: DuplicateGroupView, remove: FileEntryView, keep: FileEntryView) => {
    setError(null);
    setMoved(null);
    void ipc
      .filesTrashDuplicate(remove.path, keep.path, group.hash)
      .then(() => {
        setMoved(baseName(remove.path));
        setReport((prev) => (prev ? withoutFile(prev, group.hash, remove) : prev));
      })
      .catch((e: unknown) => setError(errorCode(e)));
  };

  const saving = report?.duplicates.reduce((sum, g) => sum + g.bytes * (g.files.length - 1), 0) ?? 0;

  return (
    <div className="stack">
      <p className="page__lead">{t("files.lead")}</p>
      {isTauri() && (
        <div className="provider__row">
          <Button variant="primary" onClick={() => load(() => ipc.filesPick(t("files.pickMessage")))} disabled={busy}>
            {t(report ? "files.pickOther" : "files.pick")}
          </Button>
          {report && (
            <Button variant="secondary" onClick={() => load(() => ipc.filesScan(report.root))} disabled={busy}>
              {t("files.rescan")}
            </Button>
          )}
          {busy && (
            <span className="provider__meta" role="status">
              {t("files.scanning")}
            </span>
          )}
        </div>
      )}
      {moved && (
        <p className="provider__result" role="status">
          {t("files.moved", { name: moved })}
        </p>
      )}
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
      {report && (
        <>
          <p className="provider__meta">
            {t("files.summary", { folder: report.root, count: report.files, size: size(report.bytes) })}
          </p>
          {report.partial && <p className="provider__meta voice-opt__warn">{t("files.partial")}</p>}
          <Card title={t("files.largest")}>
            {report.largest.length === 0 ? (
              <p className="provider__meta">{t("files.largestEmpty")}</p>
            ) : (
              <ul className="providers" aria-label={t("files.largest")}>
                {report.largest.map((f) => (
                  <li key={f.path} className="provider">
                    <FileLine file={f} root={report.root} />
                  </li>
                ))}
              </ul>
            )}
          </Card>
          <Card
            title={t("files.duplicates")}
            description={
              report.duplicates.length > 0
                ? t("files.duplicatesHint", { groups: report.duplicates.length, size: size(saving) })
                : undefined
            }
          >
            {report.duplicates.length === 0 ? (
              <p className="provider__meta">{t("files.duplicatesNone")}</p>
            ) : (
              report.duplicates.map((g) => <Group key={g.hash} group={g} root={report.root} onTrash={trash} />)
            )}
          </Card>
        </>
      )}
      <CapabilityPanel ids={DESTINATIONS.files.capabilities} />
    </div>
  );
}

function FileLine({ file, root }: { file: FileEntryView; root: string }) {
  const { t, formatDate } = useI18n();
  const size = useSize();
  const folder = folderOf(file.path, root);
  return (
    <div>
      <p className="provider__name" title={file.path}>
        {baseName(file.path)}
      </p>
      <p className="provider__meta">
        {size(file.bytes)}
        {folder && ` · ${folder}`}
        {file.modified > 0 && ` · ${t("files.modified", { date: formatDate(file.modified * 1000) })}`}
      </p>
    </div>
  );
}

function Group({
  group,
  root,
  onTrash,
}: {
  group: DuplicateGroupView;
  root: string;
  onTrash: (g: DuplicateGroupView, remove: FileEntryView, keep: FileEntryView) => void;
}) {
  const { t } = useI18n();
  const size = useSize();
  // The oldest copy (first) stays unless the owner picks another one.
  const [keepPath, setKeepPath] = useState(group.files[0]?.path ?? "");
  const [confirming, setConfirming] = useState<string | null>(null);
  const keep = group.files.find((f) => f.path === keepPath) ?? group.files[0];
  const label = t("files.group", { size: size(group.bytes), count: group.files.length });
  return (
    <fieldset className="files-group">
      <legend className="provider__meta">{label}</legend>
      <ul className="providers" aria-label={label}>
        {group.files.map((f) => {
          const kept = keep?.path === f.path;
          return (
            <li key={f.path} className="provider">
              <div className="provider__head">
                <FileLine file={f} root={root} />
                <div className="provider__row">
                  <label className="chat-toolbar__check">
                    <input
                      type="radio"
                      name={`keep-${group.hash}`}
                      checked={kept}
                      onChange={() => {
                        setKeepPath(f.path);
                        setConfirming(null);
                      }}
                    />
                    <span>{kept ? t("files.kept") : t("files.keep")}</span>
                  </label>
                  {!kept &&
                    keep &&
                    (confirming === f.path ? (
                      <>
                        <Button variant="ghost" size="sm" onClick={() => onTrash(group, f, keep)}>
                          {t("files.confirm")}
                        </Button>
                        <Button variant="ghost" size="sm" onClick={() => setConfirming(null)}>
                          {t("files.cancel")}
                        </Button>
                      </>
                    ) : (
                      <Button variant="ghost" size="sm" onClick={() => setConfirming(f.path)}>
                        {t("files.trash")}
                      </Button>
                    ))}
                </div>
              </div>
            </li>
          );
        })}
      </ul>
    </fieldset>
  );
}
