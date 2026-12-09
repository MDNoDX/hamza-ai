import { useEffect } from "react";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";

/** Keeps the menu bar icon's menu in the UI language (the icon appears once this has run). */
export function useTray(): void {
  const { t, locale } = useI18n();
  useEffect(() => {
    if (!isTauri()) return;
    void ipc
      .shellSetTray({ open: t("shell.tray.open"), stopVoice: t("shell.tray.stopVoice"), quit: t("shell.tray.quit") })
      .catch(() => undefined);
  }, [t, locale]);
}
