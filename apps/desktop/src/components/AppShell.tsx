import { Button, StatusBadge } from "@hamza/ui";
import { useEffect, useRef, type ReactNode } from "react";
import { modelPlace, useCore, type CoreState } from "../core";
import { hasShortcutKey } from "../platform";
import { useI18n } from "../i18n";
import { SECTIONS, sectionOf, type DestinationId } from "../navigation";
import { hrefFor } from "../router";
import { RefreshIcon } from "./icons";
import { Rail } from "./Rail";
import { SectionTabs } from "./SectionTabs";

function CoreBadge({ state }: { state: CoreState }) {
  const { t } = useI18n();
  switch (state.kind) {
    case "loading":
      return <StatusBadge tone="neutral" label={t("core.connecting")} />;
    case "ready":
      return <ModelBadge state={state} />;
    case "not-connected":
      return <StatusBadge tone="missing" label={t("core.notConnected")} />;
    case "error":
      return <StatusBadge tone="blocked" label={t("core.error")} />;
  }
}

/** Can anything answer, and where do questions go? The registry says. */
function ModelBadge({ state }: { state: CoreState }) {
  const { t } = useI18n();
  const place = modelPlace(state);
  return (
    <a className="topbar__model" href={hrefFor("settings", "models")}>
      <StatusBadge tone={place === "none" ? "missing" : "neutral"} label={t(MODEL_TEXT[place])} />
    </a>
  );
}

const MODEL_TEXT = { none: "core.noModel", local: "core.modelLocal", cloud: "core.modelCloud", both: "core.modelBoth" } as const;

export function AppShell({
  route,
  navigate,
  children,
}: {
  route: DestinationId;
  navigate: (id: DestinationId) => void;
  children: ReactNode;
}) {
  const { state, reload } = useCore();
  const { t } = useI18n();
  const title = t(`destinations.${route}.title`);
  const section = sectionOf(route);
  const headingRef = useRef<HTMLHeadingElement>(null);
  const firstRender = useRef(true);

  // Move focus to the new page heading after navigation (not on first load).
  useEffect(() => {
    if (firstRender.current) {
      firstRender.current = false;
      return;
    }
    headingRef.current?.focus();
    document.title = route === "home" ? "HAMZA" : `${title} · HAMZA`;
  }, [route, title]);

  // ⌘1–⌘6 (Ctrl+1–6 on Windows) jump between sections.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!hasShortcutKey(event) || event.altKey || event.shiftKey) return;
      const n = Number(event.key);
      const target = Number.isInteger(n) && n >= 1 ? SECTIONS[n - 1] : undefined;
      const landing = target?.destinations[0];
      if (landing) {
        event.preventDefault();
        navigate(landing);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [navigate]);

  return (
    <div className="shell">
      <a className="skip-link" href="#main" onClick={(e) => {
        e.preventDefault();
        headingRef.current?.focus();
      }}>
        {t("nav.skipLink")}
      </a>
      <div className="shell__ambient" aria-hidden="true" />
      <Rail active={section.id} />
      <div className="shell__body">
        <header className="topbar">
          <div className="topbar__titles">
            {section.destinations.length > 1 && route !== section.destinations[0] && (
              <p className="topbar__crumb">{t(`nav.sections.${section.id}`)}</p>
            )}
            <h1 className="topbar__title" ref={headingRef} tabIndex={-1}>
              {title}
            </h1>
          </div>
          <div className="topbar__actions">
            <CoreBadge state={state} />
            <Button variant="ghost" size="sm" onClick={reload} aria-label={t("core.refreshAria")}>
              <RefreshIcon size={16} />
              <span className="topbar__refresh-label">{t("core.refresh")}</span>
            </Button>
          </div>
        </header>
        <SectionTabs section={section} active={route} />
        {/* While loading there is nothing inside to focus, so the keyboard scrolls the page itself. */}
        <main id="main" className="page" key={route} tabIndex={state.kind === "loading" ? 0 : undefined}>
          {children}
        </main>
      </div>
    </div>
  );
}
