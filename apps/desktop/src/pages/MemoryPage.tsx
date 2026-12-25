import { useI18n } from "../i18n";
import { MemoryCard } from "../settings/MemoryCard";

/** What HAMZA remembers: see, search, edit, switch off. */
export function MemoryPage() {
  const { t } = useI18n();
  return (
    <div className="stack">
      <p className="page__lead">{t("destinations.memory.summary")}</p>
      <MemoryCard />
    </div>
  );
}
