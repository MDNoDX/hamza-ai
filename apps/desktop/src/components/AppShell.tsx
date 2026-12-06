import { Button, StatusBadge } from "@hamza/ui";
import { useEffect, useRef, type ReactNode } from "react";
import { useCore, type CoreState } from "../core";
import { DESTINATIONS, SECTIONS, sectionOf, type DestinationId } from "../navigation";
import { RefreshIcon } from "./icons";
import { Rail } from "./Rail";
import { SectionTabs } from "./SectionTabs";

function coreBadge(state: CoreState) {
  switch (state.kind) {
    case "loading":
      return <StatusBadge tone="neutral" label="Connecting…" />;
    case "ready":
      return <StatusBadge tone="available" label="Core connected" />;
    case "not-connected":
      return <StatusBadge tone="missing" label="Core not connected" />;
    case "error":
      return <StatusBadge tone="blocked" label="Core error" />;
  }
}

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
  const destination = DESTINATIONS[route];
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
    document.title = route === "home" ? "HAMZA" : `${destination.title} · HAMZA`;
  }, [route, destination.title]);

  // ⌘1–⌘7 jump between sections.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!event.metaKey || event.altKey || event.ctrlKey || event.shiftKey) return;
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
        Skip to content
      </a>
      <div className="shell__ambient" aria-hidden="true" />
      <Rail active={section.id} />
      <div className="shell__body">
        <header className="topbar">
          <div className="topbar__titles">
            {section.destinations.length > 1 && route !== section.destinations[0] && (
              <p className="topbar__crumb">{section.title}</p>
            )}
            <h1 className="topbar__title" ref={headingRef} tabIndex={-1}>
              {destination.title}
            </h1>
          </div>
          <div className="topbar__actions">
            {coreBadge(state)}
            <Button variant="ghost" size="sm" onClick={reload} aria-label="Refresh core status">
              <RefreshIcon size={16} />
              <span className="topbar__refresh-label">Refresh</span>
            </Button>
          </div>
        </header>
        <SectionTabs section={section} active={route} />
        <main id="main" className="page" key={route}>
          {children}
        </main>
      </div>
    </div>
  );
}
