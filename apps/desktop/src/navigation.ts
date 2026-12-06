/**
 * Navigation model: 7 primary sections in the rail; the 23 destinations from spec §45 appear
 * as secondary tabs only inside their section ("contextual, not all at once").
 * `capabilities` links a destination to registry ids — the only source of its status.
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
  title: string;
  /** One sentence on what this place is for. Describes intent, never claims it works. */
  summary: string;
  /** Registry capability ids that back this destination. */
  capabilities: readonly string[];
}

export interface Section {
  id: SectionId;
  title: string;
  /** Destinations in tab order; the first is the section's landing page. */
  destinations: readonly DestinationId[];
}

export const SECTIONS: readonly Section[] = [
  { id: "home", title: "Home", destinations: ["home", "activity"] },
  { id: "ask", title: "Ask", destinations: ["ask", "voice", "research", "memory"] },
  { id: "tasks", title: "Tasks", destinations: ["tasks"] },
  { id: "studio", title: "Studio", destinations: ["studio", "image", "gif", "video", "audio", "documents"] },
  { id: "mac", title: "Mac", destinations: ["mac", "storage", "files", "apps", "browser"] },
  { id: "projects", title: "Projects", destinations: ["projects"] },
  { id: "settings", title: "Settings", destinations: ["settings", "models", "integrations", "skills"] },
];

const list: readonly Destination[] = [
  { id: "home", section: "home", title: "Home", summary: "Your Mac and HAMZA at a glance — real data only.", capabilities: [] },
  { id: "activity", section: "home", title: "Activity", summary: "Every action HAMZA records in its append-only audit log.", capabilities: ["core.audit"] },
  { id: "ask", section: "ask", title: "Ask HAMZA", summary: "Talk to a cloud or local model, with approvals for anything that acts.", capabilities: ["chat.cloud", "chat.local"] },
  { id: "voice", section: "ask", title: "Live Voice", summary: "Hands-free conversation with push-to-talk and barge-in.", capabilities: ["voice.live"] },
  { id: "research", section: "ask", title: "Research", summary: "Web research that opens real pages and cites them.", capabilities: ["browser.research"] },
  { id: "memory", section: "ask", title: "Memory", summary: "What HAMZA remembers about you and your projects — viewable and editable.", capabilities: ["memory.manage"] },
  { id: "tasks", section: "tasks", title: "Tasks", summary: "Running and queued jobs with progress and cancel.", capabilities: ["tasks.queue"] },
  { id: "studio", section: "studio", title: "Creative Studio", summary: "One place for image, GIF, video, audio and document work.", capabilities: ["projects.creative"] },
  { id: "image", section: "studio", title: "Image", summary: "Local image generation and editing within the memory budget.", capabilities: ["image.generate"] },
  { id: "gif", section: "studio", title: "GIF", summary: "GIFs from video with exact size, frame rate and loop targets.", capabilities: ["media.gif"] },
  { id: "video", section: "studio", title: "Video", summary: "Transcripts, chapters and subtitles for your videos.", capabilities: ["video.subtitles", "video.generate"] },
  { id: "audio", section: "studio", title: "Audio", summary: "Recording, cleanup, loudness and text-to-speech.", capabilities: ["audio.process"] },
  { id: "documents", section: "studio", title: "Documents", summary: "PDF, Word, Excel and PowerPoint files, checked after rendering.", capabilities: ["documents.office"] },
  { id: "mac", section: "mac", title: "Mac Control", summary: "Live system metrics and app control through the native helper.", capabilities: ["system.metrics", "mac.apps"] },
  { id: "storage", section: "mac", title: "Storage", summary: "See what uses disk space and clean up reversibly.", capabilities: ["storage.scan", "storage.cleanup"] },
  { id: "files", section: "mac", title: "Files", summary: "Find and organise files without silent deletes.", capabilities: ["storage.scan"] },
  { id: "apps", section: "mac", title: "Applications", summary: "Open, quit and inspect installed apps.", capabilities: ["mac.apps"] },
  { id: "browser", section: "mac", title: "Browser", summary: "An automated browser that treats every page as untrusted data.", capabilities: ["browser.research"] },
  { id: "projects", section: "projects", title: "Projects", summary: "Your creative projects, kept non-destructive.", capabilities: ["projects.creative"] },
  { id: "settings", section: "settings", title: "Settings", summary: "This build, its data folder and your interface preferences.", capabilities: [] },
  { id: "models", section: "settings", title: "AI Models", summary: "Cloud providers and local models with size, RAM and license.", capabilities: ["chat.cloud", "chat.local", "models.manage"] },
  { id: "integrations", section: "settings", title: "Integrations", summary: "Connected accounts with minimal scopes and one-click revoke.", capabilities: ["integrations.connect"] },
  { id: "skills", section: "settings", title: "Skills", summary: "Installed skills; generated ones run only after your approval.", capabilities: ["skills.manage"] },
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
