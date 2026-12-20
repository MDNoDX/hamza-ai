import { Button } from "@hamza/ui";
import { useEffect, useState } from "react";
import type { ReminderFiredView } from "@hamza/ipc-types";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";

/** Most alerts kept on screen (older ones drop off). */
const MAX_SHOWN = 5;

/**
 * Reminders that fired while the window is open, shown until dismissed. macOS shows its own
 * notification as well; when HAMZA's notifications are off, this says how to turn them on.
 */
export function ReminderAlerts() {
  const { t, formatTime } = useI18n();
  const [alerts, setAlerts] = useState<ReminderFiredView[]>([]);

  useEffect(() => {
    if (!isTauri()) return;
    void ipc
      .remindersWatch((event) => setAlerts((list) => [event, ...list.filter((a) => a.id !== event.id)].slice(0, MAX_SHOWN)))
      .catch(() => undefined);
  }, []);

  if (alerts.length === 0) return null;
  return (
    <section className="reminder-alerts" aria-label={t("reminders.alertsLabel")}>
      {alerts.map((a) => (
        <div key={`${a.id}-${a.firedAt}`} className="reminder-alert" role="alert">
          <div className="reminder__main">
            <span className="provider__meta">
              {t("reminders.alertTitle")} · {formatTime(a.firedAt * 1000, { hour: "2-digit", minute: "2-digit" })}
            </span>
            <span className="reminder__title">{a.title}</span>
            {a.notified === "denied" && <span className="provider__meta">{t("reminders.notificationsOff")}</span>}
          </div>
          <Button variant="ghost" size="sm" onClick={() => setAlerts((list) => list.filter((x) => x !== a))}>
            {t("reminders.dismiss")}
          </Button>
        </div>
      ))}
    </section>
  );
}
