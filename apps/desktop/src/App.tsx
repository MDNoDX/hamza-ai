import { AskSessionProvider } from "./ask/session";
import { AppShell } from "./components/AppShell";
import { CoreProvider } from "./core";
import { I18nProvider } from "./i18n";
import { DESTINATIONS, type DestinationId } from "./navigation";
import { ActivityPage } from "./pages/ActivityPage";
import { AskPage } from "./pages/AskPage";
import { DestinationPage } from "./pages/DestinationPage";
import { HomePage } from "./pages/HomePage";
import { LivePage } from "./pages/LivePage";
import { MacPage } from "./pages/MacPage";
import { SkillsPage } from "./skills/SkillsPage";
import { SettingsPage } from "./pages/SettingsPage";
import { StoragePage } from "./storage/StoragePage";
import { AppsPage } from "./apps/AppsPage";
import { FilesPage } from "./files/FilesPage";
import { DocumentsPage } from "./documents/DocumentsPage";
import { ResearchPage } from "./research/ResearchPage";
import { RemindersPage } from "./reminders/RemindersPage";
import { ReminderAlerts } from "./reminders/ReminderAlerts";
import { AudioPage, GifPage, VideoPage } from "./studio/MediaStudio";
import { useEffect } from "react";
import { ipc, isTauri } from "./ipc";
import { useRoute } from "./router";
import { requestSummon } from "./voice/summon";
import { MicProvider } from "./voice/mic";
import { SpeechProvider } from "./voice/speech";
import { useTray } from "./shell/useTray";

function Page({ route }: { route: DestinationId }) {
  switch (route) {
    case "home":
      return <HomePage />;
    case "mac":
      return <MacPage />;
    case "ask":
      return <AskPage />;
    case "voice":
      return <LivePage />;
    case "skills":
      return <SkillsPage />;
    case "activity":
      return <ActivityPage />;
    case "settings":
      return <SettingsPage />;
    case "storage":
      return <StoragePage />;
    case "apps":
      return <AppsPage />;
    case "files":
      return <FilesPage />;
    case "documents":
      return <DocumentsPage />;
    case "research":
      return <ResearchPage />;
    case "reminders":
      return <RemindersPage />;
    case "gif":
      return <GifPage />;
    case "audio":
      return <AudioPage />;
    case "video":
      return <VideoPage />;
    default:
      return <DestinationPage destination={DESTINATIONS[route]} />;
  }
}

/** The global "call HAMZA" key: start a live conversation, or listen on Ask when voice is not set up. */
function Summoner({ navigate }: { navigate: (id: DestinationId) => void }) {
  useEffect(() => {
    if (!isTauri()) return;
    const call = () => {
      void ipc
        .voiceSettings()
        .then((v) => v.asr !== null && v.tts !== null)
        .catch(() => false)
        .then((live) => {
          navigate(live ? "voice" : "ask");
          requestSummon();
        });
    };
    void ipc
      .summonWatch(call)
      .then((waiting) => waiting && call())
      .catch(() => undefined);
  }, [navigate]);
  return null;
}

/** Menu bar icon in the UI language (needs the i18n context). */
function Tray() {
  useTray();
  return null;
}

export function App() {
  const [route, navigate] = useRoute();
  return (
    <I18nProvider>
      <CoreProvider>
        <AskSessionProvider>
          <MicProvider>
            <SpeechProvider>
              <Tray />
              <Summoner navigate={navigate} />
              <ReminderAlerts />
              <AppShell route={route} navigate={navigate}>
                <Page route={route} />
              </AppShell>
            </SpeechProvider>
          </MicProvider>
        </AskSessionProvider>
      </CoreProvider>
    </I18nProvider>
  );
}
