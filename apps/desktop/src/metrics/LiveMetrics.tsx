import { StatusBadge, type StatusTone } from "@hamza/ui";
import { useEffect, useState, type ReactNode } from "react";
import type { MacMetricsView, MemoryPressureView } from "@hamza/ipc-types";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc } from "../ipc";

/** How often the card re-reads the Mac while the window is visible. */
export const METRICS_INTERVAL_MS = 3000;

type Load = { kind: "loading" } | { kind: "error"; code: string } | { kind: "ready"; m: MacMetricsView };

/** Live readings from `system_metrics`. Polls only while the window is visible. */
export function LiveMetrics() {
  const { t, errorMessage } = useI18n();
  const [load, setLoad] = useState<Load>({ kind: "loading" });

  useEffect(() => {
    let alive = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const tick = () => {
      if (document.visibilityState === "hidden") {
        timer = undefined; // resumed by the visibility listener
        return;
      }
      void ipc
        .systemMetrics()
        .then((m) => alive && setLoad({ kind: "ready", m }))
        .catch((e: unknown) => alive && setLoad({ kind: "error", code: errorCode(e) }))
        .finally(() => {
          if (alive) timer = setTimeout(tick, METRICS_INTERVAL_MS);
        });
    };
    const onVisible = () => {
      if (document.visibilityState === "visible" && timer === undefined) tick();
    };
    tick();
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      alive = false;
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, []);

  if (load.kind === "loading") return <p className="muted">{t("home.metrics.loading")}</p>;
  if (load.kind === "error") {
    return (
      <p className="provider__result" role="alert">
        {errorMessage(load.code)}
      </p>
    );
  }
  return <Readings m={load.m} />;
}

/** Bar colour: plain, getting full, or at the limit. */
type Tone = "ok" | "neutral" | "warn" | "danger";

const PRESSURE_TONE: Record<MemoryPressureView, Tone> = { normal: "neutral", warning: "warn", critical: "danger" };
const PRESSURE_BADGE: Record<MemoryPressureView, StatusTone> = {
  normal: "available",
  warning: "missing",
  critical: "blocked",
};

function toneFor(percent: number): Tone {
  if (percent >= 90) return "danger";
  if (percent >= 75) return "warn";
  return "neutral";
}

function Readings({ m }: { m: MacMetricsView }) {
  const { t, formatNumber } = useI18n();
  const gb = (bytes: number) => formatNumber(bytes / 1e9, { maximumFractionDigits: 1 });
  // Memory is sold and shown in units of 1024: a 16 GB computer must say 16, not 17.2.
  const ram = (bytes: number) => formatNumber(bytes / 1024 ** 3, { maximumFractionDigits: 1 });
  const pct = (v: number) => formatNumber(Math.round(v));

  const memUsed = m.memoryTotalBytes - m.memoryAvailableBytes;
  const memPct = m.memoryTotalBytes > 0 ? (memUsed / m.memoryTotalBytes) * 100 : 0;
  const disk = m.volume;
  const diskPct = disk && disk.totalBytes > 0 ? ((disk.totalBytes - disk.availableBytes) / disk.totalBytes) * 100 : 0;
  const b = m.battery;

  return (
    <div className="metrics">
      <Gauge
        label={t("home.metrics.cpu")}
        percent={m.cpuPercent}
        value={m.cpuPercent === null ? t("home.metrics.measuring") : t("home.metrics.percent", { value: pct(m.cpuPercent) })}
        detail={
          m.load
            ? t("home.metrics.cpuDetailLoad", {
                cores: m.cpuCores,
                load: formatNumber(m.load.one, { maximumFractionDigits: 2 }),
              })
            : t("home.metrics.cpuDetail", { cores: m.cpuCores })
        }
      />
      <Gauge
        label={t("home.metrics.memory")}
        percent={memPct}
        tone={m.pressure ? PRESSURE_TONE[m.pressure] : undefined}
        value={t("home.metrics.memoryValue", { used: ram(memUsed), total: ram(m.memoryTotalBytes) })}
        detail={
          m.swapUsedBytes > 0
            ? t("home.metrics.swapUsed", { used: ram(m.swapUsedBytes) })
            : t("home.metrics.swapNone")
        }
        badge={
          m.pressure ? (
            <StatusBadge tone={PRESSURE_BADGE[m.pressure]} label={t(`home.metrics.pressure.${m.pressure}`)} />
          ) : undefined
        }
      />
      {disk ? (
        <Gauge
          label={t("home.metrics.disk")}
          percent={diskPct}
          value={t("home.metrics.diskValue", { free: gb(disk.availableBytes), total: gb(disk.totalBytes) })}
        />
      ) : (
        <Gauge label={t("home.metrics.disk")} percent={null} value={t("home.metrics.notReported")} />
      )}
      {b ? (
        <Gauge
          label={t("home.metrics.battery")}
          percent={b.percent}
          tone={b.onAc ? "ok" : b.percent <= 10 ? "danger" : b.percent <= 20 ? "warn" : "ok"}
          value={t("home.metrics.percent", { value: pct(b.percent) })}
          detail={batteryDetail(b, t)}
        />
      ) : (
        <Gauge label={t("home.metrics.battery")} percent={null} value={t("home.metrics.noBattery")} />
      )}
      <p className="metrics__note muted">{t("home.metrics.note")}</p>
    </div>
  );
}

function batteryDetail(b: NonNullable<MacMetricsView["battery"]>, t: ReturnType<typeof useI18n>["t"]): string {
  if (b.charging) return t("home.metrics.charging");
  if (b.onAc) return t("home.metrics.onAc");
  if (b.minutesRemaining === null) return t("home.metrics.estimating");
  return t("home.metrics.remaining", {
    hours: Math.floor(b.minutesRemaining / 60),
    minutes: String(b.minutesRemaining % 60).padStart(2, "0"),
  });
}

function Gauge({
  label,
  value,
  percent,
  detail,
  tone,
  badge,
}: {
  label: string;
  value: string;
  percent: number | null;
  detail?: string | undefined;
  tone?: Tone | undefined;
  badge?: ReactNode;
}) {
  const p = percent === null ? null : Math.min(100, Math.max(0, percent));
  const t = tone ?? (p === null ? "neutral" : toneFor(p));
  return (
    <div className="gauge">
      <div className="gauge__head">
        <span className="gauge__label">{label}</span>
        <span className="gauge__value">{value}</span>
      </div>
      {p !== null && (
        <div
          className="gauge__track"
          role="meter"
          aria-label={label}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(p)}
          aria-valuetext={value}
        >
          <span className={`gauge__fill gauge__fill--${t}`} style={{ width: `${p}%` }} />
        </div>
      )}
      {(detail || badge) && (
        <div className="gauge__detail">
          {detail && <span className="muted">{detail}</span>}
          {badge}
        </div>
      )}
    </div>
  );
}
