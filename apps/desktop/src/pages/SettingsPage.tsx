import { IS_WINDOWS } from "../platform";
import { Card, Skeleton } from "@hamza/ui";
import { useCore } from "../core";
import { CapabilityList } from "../components/CapabilityList";
import { CoreNotice } from "../components/CoreNotice";
import { LOCALES, useI18n } from "../i18n";
import { SECTIONS } from "../navigation";
import { useMotion, type MotionPreference } from "../motion";
import { GrantsCard } from "../settings/GrantsCard";
import { ProvidersCard } from "../settings/ProvidersCard";
import { SearchKeyCard } from "../settings/SearchKeyCard";
import { UsageCard } from "../settings/UsageCard";
import { VoiceCard } from "../settings/VoiceCard";
import { VoiceLatencyCard } from "../settings/VoiceLatencyCard";
import { MemoryCard } from "../settings/MemoryCard";
import { BackgroundCard } from "../settings/BackgroundCard";
import { PermissionsCard } from "../settings/PermissionsCard";
import { LicensesCard } from "../settings/LicensesCard";

export function SettingsPage() {
  const { state } = useCore();
  const { t } = useI18n();
  return (
    <div className="settings">
      <Card title={t("settings.build.title")} busy={state.kind === "loading"}>
        {state.kind === "loading" && (
          <>
            <span className="sr-only">{t("settings.build.loading")}</span>
            <Skeleton lines={4} />
          </>
        )}
        <CoreNotice state={state} subject="thisBuild" />
        {state.kind === "ready" && (
          <dl className="facts">
            <dt>{t("settings.build.app")}</dt>
            <dd>
              {state.info.name} {state.info.version}
            </dd>
            <dt>{t("settings.build.schema")}</dt>
            <dd>{`v${state.info.schemaVersion}`}</dd>
            <dt>{t("settings.build.journal")}</dt>
            <dd>{state.info.journalMode.toUpperCase()}</dd>
            <dt>{t("settings.build.fts")}</dt>
            <dd>{state.info.fts5 ? t("settings.build.ftsOn") : t("settings.build.ftsOff")}</dd>
            <dt>{t("settings.build.dataDir")}</dt>
            <dd>
              <code>{state.info.dataDir}</code>
            </dd>
          </dl>
        )}
      </Card>
      <LanguageCard />
      <ProvidersCard />
      <SearchKeyCard />
      <VoiceCard />
      <VoiceLatencyCard />
      <MemoryCard />
      <BackgroundCard />
      <PermissionsCard />
      <GrantsCard />
      <UsageCard />
      <MotionCard />
      <ShortcutsCard />
      <Card
        title={t("settings.registry.title")}
        description={t("settings.registry.description")}
        busy={state.kind === "loading"}
        className="settings__wide"
      >
        {state.kind === "loading" && (
          <>
            <span className="sr-only">{t("settings.registry.loading")}</span>
            <Skeleton lines={6} />
          </>
        )}
        <CoreNotice state={state} subject="capabilities" />
        {state.kind === "ready" && (
          <CapabilityList
            capabilities={state.capabilities}
            label={t("settings.registry.listLabel")}
            className="settings__registry"
          />
        )}
      </Card>
      <LicensesCard />
    </div>
  );
}

function LanguageCard() {
  const { t, locale, setLocale } = useI18n();
  return (
    <Card title={t("language.title")} description={t("language.description")}>
      <fieldset className="radio-group">
        <legend className="sr-only">{t("language.legend")}</legend>
        {LOCALES.map((value) => (
          <label key={value} className="radio">
            <input
              type="radio"
              name="locale"
              value={value}
              checked={locale === value}
              onChange={() => setLocale(value)}
            />
            <span>
              <span className="radio__label">{t(`language.${value}`)}</span>
            </span>
          </label>
        ))}
      </fieldset>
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
