/**
 * Navigation model: 7 primary sections in the rail; the 23 destinations from spec §45 appear
 * as secondary tabs only inside their section ("contextual, not all at once").
 * `capabilities` links a destination to registry ids — the only source of its status.
 * Titles and summaries live in the i18n catalog (`destinations.<id>.title|summary`,
 * `nav.sections.<id>`).
 */
export type SectionId = "home" | "ask" | "tasks" | "studio" | "mac" | "projects" | "settings";

export type DestinationId =
  | "home"
  | "activity"
  | "ask"
  | "voice"
  | "research"
  | "memory"
  | "tasks"
  | "reminders"
  | "studio"
  | "image"
  | "gif"
  | "video"
  | "audio"
  | "documents"
  | "mac"
  | "storage"
  | "files"
  | "apps"
  | "browser"
  | "projects"
  | "settings"
  | "models"
  | "integrations"
  | "skills";

export interface Destination {
  id: DestinationId;
  section: SectionId;
  /** Registry capability ids that back this destination. */
  capabilities: readonly string[];
}

export interface Section {
  id: SectionId;
  /** Destinations in tab order; the first is the section's landing page. */
  destinations: readonly DestinationId[];
}

export const SECTIONS: readonly Section[] = [
  { id: "home", destinations: ["home", "activity"] },
  { id: "ask", destinations: ["ask", "voice", "research", "memory"] },
  { id: "tasks", destinations: ["tasks", "reminders"] },
  { id: "studio", destinations: ["studio", "image", "gif", "video", "audio", "documents"] },
  { id: "mac", destinations: ["mac", "storage", "files", "apps", "browser"] },
  { id: "projects", destinations: ["projects"] },
  { id: "settings", destinations: ["settings", "models", "integrations", "skills"] },
];

const list: readonly Destination[] = [
  { id: "home", section: "home", capabilities: [] },
  { id: "activity", section: "home", capabilities: ["core.audit"] },
  { id: "ask", section: "ask", capabilities: ["chat.cloud", "chat.local"] },
  { id: "voice", section: "ask", capabilities: ["voice.live"] },
  { id: "research", section: "ask", capabilities: ["web.search", "web.read", "browser.research"] },
  { id: "memory", section: "ask", capabilities: ["memory.manage"] },
  { id: "tasks", section: "tasks", capabilities: ["tasks.queue"] },
  { id: "reminders", section: "tasks", capabilities: ["reminders.manage"] },
  { id: "studio", section: "studio", capabilities: ["projects.creative"] },
  { id: "image", section: "studio", capabilities: ["image.generate"] },
  { id: "gif", section: "studio", capabilities: ["media.gif"] },
  { id: "video", section: "studio", capabilities: ["video.subtitles", "video.generate"] },
  { id: "audio", section: "studio", capabilities: ["audio.process"] },
  { id: "documents", section: "studio", capabilities: ["documents.read", "documents.pdf", "documents.office"] },
  { id: "mac", section: "mac", capabilities: ["system.metrics", "mac.apps"] },
  { id: "storage", section: "mac", capabilities: ["storage.scan", "storage.cleanup"] },
  { id: "files", section: "mac", capabilities: ["files.find", "files.dedupe", "storage.scan"] },
  { id: "apps", section: "mac", capabilities: ["system.processes", "mac.apps", "mac.open"] },
  { id: "browser", section: "mac", capabilities: ["browser.research"] },
  { id: "projects", section: "projects", capabilities: ["projects.creative"] },
  { id: "settings", section: "settings", capabilities: [] },
  { id: "models", section: "settings", capabilities: ["chat.cloud", "chat.local", "models.manage"] },
  { id: "integrations", section: "settings", capabilities: ["integrations.connect"] },
  { id: "skills", section: "settings", capabilities: ["skills.manage"] },
];

export const DESTINATIONS: Readonly<Record<DestinationId, Destination>> = Object.fromEntries(
  list.map((d) => [d.id, d]),
) as Record<DestinationId, Destination>;

export const ALL_DESTINATIONS: readonly Destination[] = list;

export function isDestinationId(value: string): value is DestinationId {
  return Object.prototype.hasOwnProperty.call(DESTINATIONS, value);
}

export function sectionOf(id: DestinationId): Section {
  const section = SECTIONS.find((s) => s.id === DESTINATIONS[id].section);
  if (!section) throw new Error(`destination ${id} has no section`);
  return section;
}
