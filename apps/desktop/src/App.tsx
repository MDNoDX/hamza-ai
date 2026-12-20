import { AskSessionProvider } from "./ask/session";
import { AppShell } from "./components/AppShell";
import { CoreProvider } from "./core";
import { I18nProvider } from "./i18n";
import { DESTINATIONS, type DestinationId } from "./navigation";
import { ActivityPage } from "./pages/ActivityPage";
import { AskPage } from "./pages/AskPage";
import { DestinationPage } from "./pages/DestinationPage";
import { HomePage } from "./pages/HomePage";
import { SettingsPage } from "./pages/SettingsPage";
import { StoragePage } from "./storage/StoragePage";
import { AppsPage } from "./apps/AppsPage";
import { FilesPage } from "./files/FilesPage";
import { DocumentsPage } from "./documents/DocumentsPage";
import { ResearchPage } from "./research/ResearchPage";
import { RemindersPage } from "./reminders/RemindersPage";
import { ReminderAlerts } from "./reminders/ReminderAlerts";
import { AudioPage, GifPage, VideoPage } from "./studio/MediaStudio";
import { useRoute } from "./router";
import { MicProvider } from "./voice/mic";
import { SpeechProvider } from "./voice/speech";
import { useTray } from "./shell/useTray";

function Page({ route }: { route: DestinationId }) {
  switch (route) {
    case "home":
      return <HomePage />;
    case "ask":
      return <AskPage />;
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
