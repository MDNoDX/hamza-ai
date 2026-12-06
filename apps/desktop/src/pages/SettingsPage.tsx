import { Card, Skeleton } from "@hamza/ui";
import { useCore } from "../core";
import { CapabilityList } from "../components/CapabilityList";
import { CoreNotice } from "../components/CoreNotice";
import { SECTIONS } from "../navigation";
import { useMotion, type MotionPreference } from "../motion";

export function SettingsPage() {
  const { state } = useCore();
  return (
    <div className="settings">
      <Card title="This build" busy={state.kind === "loading"}>
        {state.kind === "loading" && (
          <>
            <span className="sr-only">Loading build info…</span>
            <Skeleton lines={4} />
          </>
        )}
        <CoreNotice state={state} subject="this build" />
        {state.kind === "ready" && (
          <dl className="facts">
            <dt>App</dt>
            <dd>
              {state.info.name} {state.info.version}
            </dd>
            <dt>Database schema</dt>
            <dd>v{state.info.schemaVersion}</dd>
            <dt>Journal mode</dt>
            <dd>{state.info.journalMode.toUpperCase()}</dd>
            <dt>Full-text search</dt>
            <dd>{state.info.fts5 ? "FTS5 available" : "FTS5 missing"}</dd>
            <dt>Data folder</dt>
            <dd>
              <code>{state.info.dataDir}</code>
            </dd>
          </dl>
        )}
      </Card>
      <MotionCard />
      <ShortcutsCard />
      <Card
        title="Capability registry"
        description="Every capability this build knows about, with its live status."
        busy={state.kind === "loading"}
        className="settings__wide"
      >
        {state.kind === "loading" && (
          <>
            <span className="sr-only">Loading registry…</span>
            <Skeleton lines={6} />
          </>
        )}
        <CoreNotice state={state} subject="capabilities" />
        {state.kind === "ready" && <CapabilityList capabilities={state.capabilities} label="All capabilities" className="settings__registry" />}
      </Card>
    </div>
  );
}

function MotionCard() {
  const { preference, setPreference, systemReduced } = useMotion();
  const options: { value: MotionPreference; label: string; hint: string }[] = [
    {
      value: "system",
      label: "Follow macOS",
      hint: systemReduced ? "macOS currently asks to reduce motion." : "macOS currently allows motion.",
    },
    { value: "reduce", label: "Reduce motion", hint: "Turn off animation in HAMZA regardless of macOS." },
  ];
  return (
    <Card title="Motion" description="Stored on this Mac only, in the interface.">
      <fieldset className="radio-group">
        <legend className="sr-only">Motion preference</legend>
        {options.map((o) => (
          <label key={o.value} className="radio">
            <input
              type="radio"
              name="motion"
              value={o.value}
              checked={preference === o.value}
              onChange={() => setPreference(o.value)}
            />
            <span>
              <span className="radio__label">{o.label}</span>
              <span className="radio__hint">{o.hint}</span>
            </span>
          </label>
        ))}
      </fieldset>
    </Card>
  );
}

function ShortcutsCard() {
  return (
    <Card title="Keyboard">
      <dl className="facts">
        {SECTIONS.map((s, i) => (
          <div key={s.id} className="facts__row">
            <dt>
              <kbd>⌘</kbd>
              <kbd>{i + 1}</kbd>
            </dt>
            <dd>{s.title}</dd>
          </div>
        ))}
        <div className="facts__row">
          <dt>
            <kbd>↑</kbd>
            <kbd>↓</kbd>
          </dt>
          <dd>Move between sections in the sidebar</dd>
        </div>
      </dl>
    </Card>
  );
}
