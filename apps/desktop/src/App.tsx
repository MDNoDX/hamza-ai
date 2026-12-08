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
import { useRoute } from "./router";
import { MicProvider } from "./voice/mic";
import { SpeechProvider } from "./voice/speech";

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
    default:
      return <DestinationPage destination={DESTINATIONS[route]} />;
  }
}

export function App() {
  const [route, navigate] = useRoute();
  return (
    <I18nProvider>
      <CoreProvider>
        <AskSessionProvider>
          <MicProvider>
            <SpeechProvider>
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
