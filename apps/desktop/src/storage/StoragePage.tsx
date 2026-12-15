import { Button, Card } from "@hamza/ui";
import { useState } from "react";
import type { StorageAreaView, StorageItemView } from "@hamza/ipc-types";
import { CapabilityPanel } from "../components/CapabilityPanel";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { DESTINATIONS } from "../navigation";

/** Areas whose ids have message keys; anything else is skipped rather than shown raw. */
const AREA_IDS = ["downloads", "caches", "xcode_derived", "simulator_caches", "logs", "trash"] as const;
type AreaId = (typeof AREA_IDS)[number];
const isAreaId = (id: string): id is AreaId => (AREA_IDS as readonly string[]).includes(id);

/** Disk space: measure the known areas, move chosen top-level items to the Trash. */
export function StoragePage() {
  const { t, errorMessage } = useI18n();
  const [areas, setAreas] = useState<StorageAreaView[] | null>(null);
  const [scanning, setScanning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [moved, setMoved] = useState<string | null>(null);

  const scan = () => {
    setScanning(true);
    setError(null);
    setMoved(null);
    void ipc
      .storageScan()
      .then(setAreas)
      .catch((e: unknown) => setError(errorCode(e)))
      .finally(() => setScanning(false));
  };

  const trash = (item: StorageItemView) => {
    setError(null);
    setMoved(null);
    void ipc
      .storageTrash(item.path)
      .then(() => {
        setMoved(item.name);
        setAreas((prev) =>
          prev?.map((a) =>
            a.top.some((i) => i.path === item.path)
              ? {
                  ...a,
                  bytes: a.bytes === null ? null : Math.max(0, a.bytes - item.bytes),
                  top: a.top.filter((i) => i.path !== item.path),
                }
              : a,
          ) ?? null,
        );
      })
      .catch((e: unknown) => setError(errorCode(e)));
  };

  return (
    <div className="stack">
      <p className="page__lead">{t("disk.lead")}</p>
      {isTauri() && (
        <div className="provider__row">
          <Button variant="primary" onClick={scan} disabled={scanning}>
            {t(areas ? "disk.rescan" : "disk.scan")}
          </Button>
          {scanning && (
            <span className="provider__meta" role="status">
              {t("disk.scanning")}
            </span>
          )}
        </div>
      )}
      {moved && (
        <p className="provider__result" role="status">
          {t("disk.moved", { name: moved })}
        </p>
      )}
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
      {areas?.filter((a) => isAreaId(a.id)).map((a) => <Area key={a.id} area={a} onTrash={trash} />)}
      <CapabilityPanel ids={DESTINATIONS.storage.capabilities} />
    </div>
  );
}

export function useSize() {
  const { formatNumber } = useI18n();
  return (bytes: number) =>
    bytes >= 1e9
      ? `${formatNumber(bytes / 1e9, { maximumFractionDigits: 1 })} GB`
      : `${formatNumber(Math.max(bytes / 1e6, 0), { maximumFractionDigits: bytes >= 1e7 ? 0 : 1 })} MB`;
}

function Area({ area, onTrash }: { area: StorageAreaView; onTrash: (i: StorageItemView) => void }) {
  const { t } = useI18n();
  const size = useSize();
  const id = area.id as AreaId;
  const description =
    area.bytes === null
      ? t("disk.unknown")
      : `${t("disk.total", { size: size(area.bytes) })} · ${t(`disk.hint.${id}`)}`;
  return (
    <Card title={t(`disk.areas.${id}`)} description={description}>
      {area.partial && <p className="provider__meta voice-opt__warn">{t("disk.partial")}</p>}
      {area.bytes !== null && area.top.length === 0 && <p className="provider__meta">{t("disk.empty")}</p>}
      {area.top.length > 0 && (
        <ul className="providers" aria-label={t(`disk.areas.${id}`)}>
          {area.top.map((i) => (
            <Item key={i.path} item={i} cleanable={area.cleanable} onTrash={onTrash} />
          ))}
        </ul>
      )}
    </Card>
  );
}

function Item({
  item,
  cleanable,
  onTrash,
}: {
  item: StorageItemView;
  cleanable: boolean;
  onTrash: (i: StorageItemView) => void;
}) {
  const { t } = useI18n();
  const size = useSize();
  const [confirming, setConfirming] = useState(false);
  return (
    <li className="provider">
      <div className="provider__head">
        <div>
          <p className="provider__name">{item.name}</p>
          <p className="provider__meta">
            {size(item.bytes)}
            {item.isDir && ` · ${t("disk.folder")}`}
          </p>
        </div>
        {cleanable && (
          <div className="provider__row">
            {confirming ? (
              <>
                <Button variant="ghost" size="sm" onClick={() => onTrash(item)}>
                  {t("disk.confirm")}
                </Button>
                <Button variant="ghost" size="sm" onClick={() => setConfirming(false)}>
                  {t("disk.cancel")}
                </Button>
              </>
            ) : (
              <Button variant="ghost" size="sm" onClick={() => setConfirming(true)}>
                {t("disk.trash")}
              </Button>
            )}
          </div>
        )}
      </div>
    </li>
  );
}
