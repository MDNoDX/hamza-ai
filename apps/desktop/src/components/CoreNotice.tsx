import { Button, EmptyState, StatusBadge } from "@hamza/ui";
import { useCoreActions, type CoreState } from "../core";
import { useI18n, type Messages } from "../i18n";
import { PlugIcon } from "./icons";

export type NoticeSubject = keyof Messages["coreNotice"]["subjects"];

/** The command that starts the app; a technical identifier, shown as is. */
const DEV_COMMAND = "pnpm tauri dev";

/** What to show instead of core data when there is none. Returns null when data is ready. */
export function CoreNotice({ state, subject }: { state: CoreState; subject: NoticeSubject }) {
  const { t, rich, errorMessage } = useI18n();
  const { reload } = useCoreActions();
  switch (state.kind) {
    case "ready":
    case "loading":
      return null;
    case "not-connected":
      return (
        <EmptyState
          title={t("coreNotice.notConnectedTitle")}
          level={2}
          icon={<PlugIcon size={18} />}
          footer={<StatusBadge tone="missing" label={t("status.missing")} />}
        >
          <p>
            {rich("coreNotice.notConnectedBody", {
              subject: t(`coreNotice.subjects.${subject}`),
              command: <code>{DEV_COMMAND}</code>,
            })}
          </p>
        </EmptyState>
      );
    case "error":
      return (
        <EmptyState
          title={t("coreNotice.errorTitle")}
          level={2}
          icon={<PlugIcon size={18} />}
          footer={reload && <Button onClick={reload}>{t("coreNotice.retry")}</Button>}
        >
          <p role="alert">{errorMessage(state.code)}</p>
          <p className="muted">
            <code>{state.message}</code>
          </p>
        </EmptyState>
      );
  }
}
