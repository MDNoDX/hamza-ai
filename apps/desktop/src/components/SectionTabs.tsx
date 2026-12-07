import { type DestinationId, type Section } from "../navigation";
import { useI18n } from "../i18n";
import { hrefFor } from "../router";

/** Secondary destinations of the current section only. Hidden when a section has one page. */
export function SectionTabs({ section, active }: { section: Section; active: DestinationId }) {
  const { t } = useI18n();
  if (section.destinations.length < 2) return null;
  return (
    <nav className="tabs" aria-label={t("nav.sectionPages", { section: t(`nav.sections.${section.id}`) })}>
      <ul className="tabs__list">
        {section.destinations.map((id) => (
          <li key={id}>
            <a className="tabs__link" href={hrefFor(id)} aria-current={id === active ? "page" : undefined}>
              {t(`destinations.${id}.title`)}
            </a>
          </li>
        ))}
      </ul>
    </nav>
  );
}
