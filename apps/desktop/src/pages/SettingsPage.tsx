import { Card, Skeleton } from "@hamza/ui";
import { useEffect, type ReactNode } from "react";
import { CoreNotice } from "../components/CoreNotice";
import { LanguageChoice } from "../components/LanguageChoice";
import { useCore } from "../core";
import { useI18n } from "../i18n";
import { useMotion, type MotionPreference } from "../motion";
import { SECTIONS } from "../navigation";
import { IS_WINDOWS } from "../platform";
import { hrefFor, usePart } from "../router";
import { BuildCard, RegistryCard, RoadmapCard } from "../settings/AboutCards";
import { BackgroundCard } from "../settings/BackgroundCard";
import { GrantsCard } from "../settings/GrantsCard";
import { LicensesCard } from "../settings/LicensesCard";
import { PermissionsCard } from "../settings/PermissionsCard";
import { ProvidersCard } from "../settings/ProvidersCard";
import { SearchKeyCard } from "../settings/SearchKeyCard";
import { UsageCard } from "../settings/UsageCard";
import { VoiceCard } from "../settings/VoiceCard";
import { VoiceLatencyCard } from "../settings/VoiceLatencyCard";
import { MicCheckCard } from "../voice/MicCheckCard";

/** One group is shown at a time; `#/settings/models` opens it directly. */
const GROUPS = ["general", "models", "voice", "privacy", "about"] as const;
type Group = (typeof GROUPS)[number];

const isGroup = (value: string): value is Group => (GROUPS as readonly string[]).includes(value);

export function SettingsPage() {
  const { state } = useCore();
  const { t } = useI18n();
  const part = usePart();
  const group: Group = isGroup(part) ? part : "general";
  useEffect(() => {
    document.getElementById("main")?.scrollTo?.(0, 0);
  }, [group]);
  return (
    <div className="settings-page">
      <nav className="settings-nav" aria-label={t("settings.groups.label")}>
        <ul>
          {GROUPS.map((id) => (
            <li key={id}>
              <a className="tabs__link" href={hrefFor("settings", id)} aria-current={id === group ? "page" : undefined}>
                {t(`settings.groups.${id}`)}
              </a>
            </li>
          ))}
        </ul>
      </nav>
      <div className={WIDE.has(group) ? "settings settings--wide" : "settings"}>
        <CoreNotice state={state} subject="thisBuild" />
        {CONTENT[group]}
      </div>
    </div>
  );
}

/** Long cards read better one under another. */
const WIDE: ReadonlySet<Group> = new Set(["models", "voice", "privacy"]);

const CONTENT: Record<Group, ReactNode> = {
  general: (
    <>
      <LanguageCard />
      <BackgroundCard />
      <MotionCard />
      <ShortcutsCard />
    </>
  ),
  models: (
    <>
      <ProvidersCard />
      <SearchKeyCard />
      <UsageCard />
    </>
  ),
  voice: (
    <>
      <MicCheckCard />
      <VoiceCard />
    </>
  ),
  privacy: (
    <>
      <PermissionsCard />
      <GrantsCard />
    </>
  ),
  about: <About />,
};

function About() {
  const { state } = useCore();
  const { t } = useI18n();
  return (
    <>
      {state.kind === "loading" && (
        <Card title={t("settings.build.title")} busy>
          <span className="sr-only">{t("settings.build.loading")}</span>
          <Skeleton lines={4} />
        </Card>
      )}
      {state.kind === "ready" && (
        <>
          <BuildCard state={state} />
          <RoadmapCard capabilities={state.capabilities} />
          <RegistryCard capabilities={state.capabilities} />
        </>
      )}
      <VoiceLatencyCard />
      <LicensesCard />
    </>
  );
}

function LanguageCard() {
  const { t } = useI18n();
  return (
    <Card title={t("language.title")} description={t("language.description")}>
      <LanguageChoice />
    </Card>
  );
}

function MotionCard() {
  const { t } = useI18n();
  const { preference, setPreference, systemReduced } = useMotion();
  const options: { value: MotionPreference; label: string; hint: string }[] = [
    {
      value: "system",
      label: t("settings.motion.systemLabel"),
      hint: systemReduced ? t("settings.motion.systemHintReduced") : t("settings.motion.systemHintAllowed"),
    },
    { value: "reduce", label: t("settings.motion.reduceLabel"), hint: t("settings.motion.reduceHint") },
  ];
  return (
    <Card title={t("settings.motion.title")} description={t("settings.motion.description")}>
      <fieldset className="radio-group">
        <legend className="sr-only">{t("settings.motion.legend")}</legend>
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
  const { t } = useI18n();
  return (
    <Card title={t("settings.keyboard.title")}>
      <dl className="facts">
        {SECTIONS.map((s, i) => (
          <div key={s.id} className="facts__row">
            <dt>
              <kbd>{IS_WINDOWS ? "Ctrl" : "⌘"}</kbd>
              <kbd>{i + 1}</kbd>
            </dt>
            <dd>{t(`nav.sections.${s.id}`)}</dd>
          </div>
        ))}
        <div className="facts__row">
          <dt>
            <kbd>↑</kbd>
            <kbd>↓</kbd>
          </dt>
          <dd>{t("settings.keyboard.moveBetween")}</dd>
        </div>
      </dl>
    </Card>
  );
}
