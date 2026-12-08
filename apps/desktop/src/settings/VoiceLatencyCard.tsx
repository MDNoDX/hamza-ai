import { Button, Card, EmptyState } from "@hamza/ui";
import { useI18n, type MessageKey } from "../i18n";
import { useVoiceTurns, voiceTrace, type VoiceTurn } from "../voice/trace";

/** One column: a duration between two stages of a turn (absent when the turn did not reach both). */
interface Column {
  label: MessageKey;
  value: (t: VoiceTurn) => number | undefined;
}

const span = (t: VoiceTurn, from: keyof VoiceTurn["stages"], to: keyof VoiceTurn["stages"]) => {
  const a = t.stages[from];
  const b = t.stages[to];
  return a === undefined || b === undefined ? undefined : b - a;
};

const COLUMNS: Column[] = [
  { label: "latency.col.audio", value: (t) => t.audioMs },
  { label: "latency.col.asr", value: (t) => span(t, "speechEnd", "asrFinal") },
  { label: "latency.col.send", value: (t) => span(t, "asrFinal", "sent") },
  { label: "latency.col.firstToken", value: (t) => span(t, "sent", "firstToken") },
  { label: "latency.col.reply", value: (t) => span(t, "sent", "replyDone") },
  { label: "latency.col.tts", value: (t) => span(t, "ttsRequest", "ttsReady") },
  { label: "latency.col.total", value: (t) => span(t, "speechEnd", "playbackStart") },
];

export function median(values: number[]): number | undefined {
  if (values.length === 0) return undefined;
  const s = [...values].sort((a, b) => a - b);
  const mid = Math.floor(s.length / 2);
  return s.length % 2 ? s[mid] : Math.round(((s[mid - 1] ?? 0) + (s[mid] ?? 0)) / 2);
}

/**
 * Developer panel: measured stage latencies of recent voice turns (speech end → text → first
 * token → reply → speech audio → playback). Measured in the UI; nothing is estimated.
 */
export function VoiceLatencyCard() {
  const { t, formatNumber, formatTime } = useI18n();
  const turns = useVoiceTurns();
  const ms = (v: number | undefined) => (v === undefined ? "—" : t("latency.ms", { ms: formatNumber(v) }));
  const done = turns.filter((x) => x.outcome !== "open");

  return (
    <Card
      title={t("latency.title")}
      description={t("latency.description")}
      className="settings__wide"
      aside={
        done.length > 0 ? (
          <Button variant="ghost" size="sm" onClick={() => voiceTrace.clear()}>
            {t("latency.clear")}
          </Button>
        ) : undefined
      }
    >
      {turns.length === 0 ? (
        <EmptyState title={t("latency.emptyTitle")}>
          <p>{t("latency.emptyBody")}</p>
        </EmptyState>
      ) : (
        <div className="usage-scroll">
          <table className="usage-table" aria-label={t("latency.title")}>
            <thead>
              <tr>
                <th>{t("latency.col.time")}</th>
                {COLUMNS.map((c) => (
                  <th key={c.label} className="num">
                    {t(c.label)}
                  </th>
                ))}
                <th>{t("latency.col.outcome")}</th>
              </tr>
            </thead>
            <tbody>
              {turns.map((turn) => (
                <tr key={turn.id}>
                  <td>{formatTime(turn.startedAt, { hour: "2-digit", minute: "2-digit", second: "2-digit" })}</td>
                  {COLUMNS.map((c) => (
                    <td key={c.label} className="num">
                      {ms(c.value(turn))}
                    </td>
                  ))}
                  <td>{t(`latency.outcome.${turn.outcome}`)}</td>
                </tr>
              ))}
            </tbody>
            {done.length > 1 && (
              <tfoot>
                <tr>
                  <th scope="row">{t("latency.median")}</th>
                  {COLUMNS.map((c) => (
                    <td key={c.label} className="num">
                      {ms(median(done.map(c.value).filter((v): v is number => v !== undefined)))}
                    </td>
                  ))}
                  <td />
                </tr>
              </tfoot>
            )}
          </table>
        </div>
      )}
    </Card>
  );
}
