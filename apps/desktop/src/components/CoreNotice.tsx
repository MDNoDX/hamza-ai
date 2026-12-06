import { EmptyState, StatusBadge } from "@hamza/ui";
import type { CoreState } from "../core";
import { PlugIcon } from "./icons";

/** What to show instead of core data when there is none. Returns null when data is ready. */
export function CoreNotice({ state, subject }: { state: CoreState; subject: string }) {
  switch (state.kind) {
    case "ready":
    case "loading":
      return null;
    case "not-connected":
      return (
        <EmptyState
          title="Core not connected"
          icon={<PlugIcon size={18} />}
          footer={<StatusBadge tone="missing" label="Not connected" />}
        >
          <p>
            This window is running outside the HAMZA app, so there is no core to ask about {subject}. Start it with{" "}
            <code>pnpm tauri dev</code>.
          </p>
        </EmptyState>
      );
    case "error":
      return (
        <EmptyState title="Core error" icon={<PlugIcon size={18} />} footer={<StatusBadge tone="blocked" label="Error" />}>
          <p role="alert">{state.message}</p>
        </EmptyState>
      );
  }
}
