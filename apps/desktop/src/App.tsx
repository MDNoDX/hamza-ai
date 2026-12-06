import { useEffect, useState } from "react";
import { Button, Card, StatusBadge } from "@hamza/ui";
import { ipc, isTauri, type AppInfo, type AuditSummary, type CapabilityView } from "./ipc";
import { presentStatus } from "./status";

type CoreState =
  | { kind: "loading" }
  | { kind: "not-connected" }
  | { kind: "error"; message: string }
  | { kind: "ready"; info: AppInfo; capabilities: CapabilityView[]; audit: AuditSummary };

async function loadCore(): Promise<CoreState> {
  if (!isTauri()) return { kind: "not-connected" };
  try {
    const [info, capabilities, audit] = await Promise.all([
      ipc.appInfo(),
      ipc.capabilities(),
      ipc.auditSummary(),
    ]);
    return { kind: "ready", info, capabilities, audit };
  } catch (error) {
    return { kind: "error", message: error instanceof Error ? error.message : String(error) };
  }
}

export function App() {
  const [state, setState] = useState<CoreState>({ kind: "loading" });
  const [reloadKey, setReloadKey] = useState(0);

  useEffect(() => {
    let cancelled = false;
    void loadCore().then((next) => {
      if (!cancelled) setState(next);
    });
    return () => {
      cancelled = true;
    };
  }, [reloadKey]);

  return (
    <div className="app">
      <header className="app__header">
        <div>
          <h1 className="app__brand">HAMZA</h1>
          <p className="app__tagline">Local-first companion for your Mac · foundation build</p>
        </div>
        <Button
          variant="ghost"
          size="sm"
          onClick={() => {
            setState({ kind: "loading" });
            setReloadKey((k) => k + 1);
          }}
        >
          Refresh
        </Button>
      </header>
      <main className="app__main" aria-busy={state.kind === "loading"}>
        <CoreBody state={state} />
      </main>
    </div>
  );
}

function CoreBody({ state }: { state: CoreState }) {
  switch (state.kind) {
    case "loading":
      return <p className="app__notice">Connecting to HAMZA core…</p>;
    case "not-connected":
      return (
        <Card title="Core not connected" aside={<StatusBadge tone="missing" label="Not connected" />}>
          <p className="app__notice">
            This page is running outside the HAMZA app, so there is no core to talk to. Start it with{" "}
            <code>pnpm tauri dev</code>.
          </p>
        </Card>
      );
    case "error":
      return (
        <Card title="Core error" aside={<StatusBadge tone="blocked" label="Error" />}>
          <p className="app__notice" role="alert">
            {state.message}
          </p>
        </Card>
      );
    case "ready":
      return (
        <div className="app__grid">
          <CoreCard info={state.info} />
          <AuditCard audit={state.audit} />
          <CapabilitiesCard capabilities={state.capabilities} />
        </div>
      );
  }
}

function CoreCard({ info }: { info: AppInfo }) {
  return (
    <Card title="Core" description={`${info.name} ${info.version}`} aside={<StatusBadge tone="available" label="Running" />}>
      <dl className="facts">
        <dt>Database schema</dt>
        <dd>v{info.schemaVersion}</dd>
        <dt>Journal mode</dt>
        <dd>{info.journalMode.toUpperCase()}</dd>
        <dt>Full-text search</dt>
        <dd>{info.fts5 ? "FTS5 available" : "FTS5 missing"}</dd>
        <dt>Data folder</dt>
        <dd>
          <code>{info.dataDir}</code>
        </dd>
      </dl>
    </Card>
  );
}

function AuditCard({ audit }: { audit: AuditSummary }) {
  const chainOk = audit.chain.state === "valid";
  return (
    <Card
      title="Activity log"
      description={`${audit.records} append-only ${audit.records === 1 ? "record" : "records"}`}
      aside={
        <StatusBadge
          tone={chainOk ? "available" : "blocked"}
          label={chainOk ? "Chain verified" : "Chain broken"}
          {...(audit.chain.state === "broken" ? { title: `First bad record: #${audit.chain.at_seq}` } : {})}
        />
      }
    >
      {audit.recent.length === 0 ? (
        <p className="app__notice">No activity yet.</p>
      ) : (
        <ol className="audit-list">
          {audit.recent.map((r) => (
            <li key={r.seq}>
              <span className="audit-list__seq">#{r.seq}</span>
              <span className="audit-list__cap">{r.capability}</span>
              <span className="audit-list__outcome">{r.outcome}</span>
              <time dateTime={new Date(r.ts * 1000).toISOString()}>{new Date(r.ts * 1000).toLocaleString()}</time>
            </li>
          ))}
        </ol>
      )}
    </Card>
  );
}

function CapabilitiesCard({ capabilities }: { capabilities: CapabilityView[] }) {
  return (
    <Card
      title="Capabilities"
      description="Status comes from the capability registry. Nothing is shown as working until it is."
      className="app__wide"
    >
      <ul className="cap-list">
        {capabilities.map((cap) => {
          const s = presentStatus(cap.status);
          return (
            <li key={cap.id} className="cap-list__item">
              <div>
                <p className="cap-list__title">{cap.title}</p>
                <p className="cap-list__desc">{cap.description}</p>
                {s.detail && <p className="cap-list__detail">{s.detail}</p>}
              </div>
              <StatusBadge tone={s.tone} label={s.label} />
            </li>
          );
        })}
      </ul>
    </Card>
  );
}
