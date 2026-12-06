import { useRef, type KeyboardEvent } from "react";
import { SECTIONS, type SectionId } from "../navigation";
import { hrefFor } from "../router";
import { BrandMark } from "./BrandMark";
import { SECTION_ICONS } from "./icons";

/** Primary navigation. Arrow keys move between sections; ⌘1–⌘7 work from anywhere (AppShell). */
export function Rail({ active }: { active: SectionId }) {
  const listRef = useRef<HTMLUListElement>(null);

  const onKeyDown = (event: KeyboardEvent<HTMLUListElement>) => {
    const links = Array.from(listRef.current?.querySelectorAll<HTMLAnchorElement>("a") ?? []);
    const index = links.indexOf(document.activeElement as HTMLAnchorElement);
    if (index < 0) return;
    const next =
      event.key === "ArrowDown"
        ? (index + 1) % links.length
        : event.key === "ArrowUp"
          ? (index - 1 + links.length) % links.length
          : event.key === "Home"
            ? 0
            : event.key === "End"
              ? links.length - 1
              : -1;
    if (next >= 0) {
      event.preventDefault();
      links[next]?.focus();
    }
  };

  return (
    <nav className="rail" aria-label="Primary">
      <a className="rail__brand" href={hrefFor("home")} aria-label="HAMZA home">
        <BrandMark size={30} />
      </a>
      <ul className="rail__list" ref={listRef} onKeyDown={onKeyDown}>
        {SECTIONS.map((section, i) => {
          const Icon = SECTION_ICONS[section.id];
          const current = section.id === active;
          const landing = section.destinations[0] ?? "home";
          return (
            <li key={section.id} className={section.id === "settings" ? "rail__item rail__item--end" : "rail__item"}>
              <a
                className="rail__link"
                href={hrefFor(landing)}
                aria-current={current ? "page" : undefined}
                aria-keyshortcuts={`Meta+${i + 1}`}
                title={`${section.title} (⌘${i + 1})`}
              >
                <span className="rail__icon">
                  <Icon size={20} />
                </span>
                <span className="rail__label">{section.title}</span>
              </a>
            </li>
          );
        })}
      </ul>
    </nav>
  );
}
