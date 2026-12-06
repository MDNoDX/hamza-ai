import { AppShell } from "./components/AppShell";
import { CoreProvider } from "./core";
import { DESTINATIONS, type DestinationId } from "./navigation";
import { ActivityPage } from "./pages/ActivityPage";
import { AskPage } from "./pages/AskPage";
import { DestinationPage } from "./pages/DestinationPage";
import { HomePage } from "./pages/HomePage";
import { SettingsPage } from "./pages/SettingsPage";
import { useRoute } from "./router";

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
    <CoreProvider>
      <AppShell route={route} navigate={navigate}>
        <Page route={route} />
      </AppShell>
    </CoreProvider>
  );
}
