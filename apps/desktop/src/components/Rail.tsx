import { useRef, type KeyboardEvent } from "react";
import { useI18n } from "../i18n";
import { SECTIONS, type SectionId } from "../navigation";
import { IS_WINDOWS } from "../platform";
import { hrefFor } from "../router";
import { BrandMark } from "./BrandMark";
import { SECTION_ICONS } from "./icons";

/** Primary navigation. Arrow keys move between sections; ⌘1–⌘6 work from anywhere (AppShell). */
export function Rail({ active }: { active: SectionId }) {
  const { t } = useI18n();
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
    <nav className="rail" aria-label={t("nav.primary")}>
      <a className="rail__brand" href={hrefFor("home")} aria-label={t("nav.brandHome")}>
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
                aria-keyshortcuts={`${IS_WINDOWS ? "Control" : "Meta"}+${i + 1}`}
                title={t("nav.shortcut", { section: t(`nav.sections.${section.id}`), n: i + 1 })}
              >
                <span className="rail__icon">
                  <Icon size={20} />
                </span>
                <span className="rail__label">{t(`nav.sections.${section.id}`)}</span>
              </a>
            </li>
          );
        })}
      </ul>
    </nav>
  );
}
