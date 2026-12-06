import { DESTINATIONS, type DestinationId, type Section } from "../navigation";
import { hrefFor } from "../router";

/** Secondary destinations of the current section only. Hidden when a section has one page. */
export function SectionTabs({ section, active }: { section: Section; active: DestinationId }) {
  if (section.destinations.length < 2) return null;
  return (
    <nav className="tabs" aria-label={`${section.title} pages`}>
      <ul className="tabs__list">
        {section.destinations.map((id) => (
          <li key={id}>
            <a className="tabs__link" href={hrefFor(id)} aria-current={id === active ? "page" : undefined}>
              {DESTINATIONS[id].title}
            </a>
          </li>
        ))}
      </ul>
    </nav>
  );
}
