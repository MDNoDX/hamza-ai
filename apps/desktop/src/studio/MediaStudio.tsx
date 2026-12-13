import { Button, Card } from "@hamza/ui";
import { useId, useState, type ReactNode } from "react";
import type { MediaInfoView, MediaResultView, TranscribeProgressView, TranscriptFilesView } from "@hamza/ipc-types";
import { CapabilityPanel } from "../components/CapabilityPanel";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { DESTINATIONS } from "../navigation";

const mb = (bytes: number) => (bytes / 1e6).toFixed(1);

/** Pick a file, show what it is, run one job, show the new file. */
function Studio({
  lead,
  pickMessage,
  accept,
  children,
  run,
  capabilities,
}: {
  lead: string;
  pickMessage: string;
  accept: (m: MediaInfoView) => boolean;
  children?: ReactNode;
  run: (m: MediaInfoView) => Promise<MediaResultView>;
  capabilities: readonly string[];
}) {
  const { t, errorMessage } = useI18n();
  const [file, setFile] = useState<MediaInfoView | null>(null);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<MediaResultView | null>(null);
  const [error, setError] = useState<string | null>(null);

  const pick = () => {
    setError(null);
    setResult(null);
    void ipc
      .mediaPick(pickMessage)
      .then((m) => {
        if (m) setFile(m);
      })
      .catch((e: unknown) => setError(errorCode(e)));
  };
  const go = (m: MediaInfoView) => {
    setBusy(true);
    setError(null);
    setResult(null);
    void run(m)
      .then(setResult)
      .catch((e: unknown) => setError(errorCode(e)))
      .finally(() => setBusy(false));
  };
  const reveal = (path: string) => {
    void ipc.mediaReveal(path).catch((e: unknown) => setError(errorCode(e)));
  };

  const ok = file ? accept(file) : false;
  return (
    <div className="stack">
      <p className="page__lead">{lead}</p>
      {isTauri() && (
        <Card title={t("studio.file")}>
          <div className="provider__row">
            <Button variant={file ? "ghost" : "primary"} onClick={pick} disabled={busy}>
              {t(file ? "studio.pickOther" : "studio.pick")}
            </Button>
          </div>
          {file && (
            <div className="provider">
              <p className="provider__name">{file.name}</p>
              <p className="provider__meta">
                {[
                  file.durationSeconds !== null && t("studio.seconds", { n: file.durationSeconds.toFixed(1) }),
                  file.width !== null && file.height !== null && `${file.width}×${file.height}`,
                  file.fps !== null && t("studio.fps", { n: file.fps }),
                  file.hasAudio ? t("studio.withSound") : t("studio.noSound"),
                ]
                  .filter(Boolean)
                  .join(" · ")}
              </p>
              {!ok && (
                <p className="provider__result" role="alert">
                  {t("studio.wrongKind")}
                </p>
              )}
            </div>
          )}
          {file && ok && (
            <>
              {children}
              <div className="provider__row">
                <Button variant="primary" onClick={() => go(file)} disabled={busy}>
                  {t("studio.make")}
                </Button>
                {busy && (
                  <span className="provider__meta" role="status">
                    {t("studio.working")}
                  </span>
                )}
              </div>
            </>
          )}
          {result && (
            <div className="provider__row" role="status">
              <p className="provider__result">{t("studio.saved", { mb: mb(result.bytes), path: result.output })}</p>
              <Button variant="ghost" size="sm" onClick={() => reveal(result.output)}>
                {t("studio.reveal")}
              </Button>
            </div>
          )}
          {error && (
            <p className="provider__result" role="alert">
              {errorMessage(error)}
            </p>
          )}
        </Card>
      )}
      <CapabilityPanel ids={capabilities} />
    </div>
  );
}

function NumberField({
  label,
  value,
  onChange,
  min,
  max,
  step,
}: {
  label: string;
  value: number;
  onChange: (n: number) => void;
  min: number;
  max: number;
  step: number;
}) {
  const id = useId();
  return (
    <label className="studio__field" htmlFor={id}>
      <span>{label}</span>
      <input
        id={id}
        type="number"
        className="memory__input"
        value={value}
        min={min}
        max={max}
        step={step}
        onChange={(e) => {
          const n = Number(e.target.value);
          if (Number.isFinite(n)) onChange(Math.min(max, Math.max(min, n)));
        }}
      />
    </label>
  );
}

function Choice<T extends string | number>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: T;
  options: readonly T[];
  onChange: (v: T) => void;
}) {
  const id = useId();
  return (
    <label className="studio__field" htmlFor={id}>
      <span>{label}</span>
      <select
        id={id}
        className="memory__kind"
        value={String(value)}
        onChange={(e) => {
          const hit = options.find((o) => String(o) === e.target.value);
          if (hit !== undefined) onChange(hit);
        }}
      >
        {options.map((o) => (
          <option key={String(o)} value={String(o)}>
            {String(o)}
          </option>
        ))}
      </select>
    </label>
  );
}

/** GIF studio: part of a video → a new GIF in ~/Movies/HAMZA. */
export function GifPage() {
  const { t } = useI18n();
  const [start, setStart] = useState(0);
  const [length, setLength] = useState(5);
  const [width, setWidth] = useState(480);
  const [fps, setFps] = useState(12);
  const [loop, setLoop] = useState(true);
  return (
    <Studio
      lead={t("studio.gifLead")}
      pickMessage={t("studio.pickVideo")}
      accept={(m) => m.hasVideo}
      capabilities={DESTINATIONS.gif.capabilities}
      run={(m) =>
        ipc.mediaGif(m.path, {
          startSeconds: start,
          durationSeconds: length,
          width,
          fps,
          loopForever: loop,
        })
      }
    >
      <div className="studio__fields">
        <NumberField label={t("studio.start")} value={start} onChange={setStart} min={0} max={86400} step={0.5} />
        <NumberField label={t("studio.length")} value={length} onChange={setLength} min={0.5} max={30} step={0.5} />
        <Choice label={t("studio.width")} value={width} options={[320, 480, 640, 720, 1080] as const} onChange={setWidth} />
        <Choice label={t("studio.fpsLabel")} value={fps} options={[8, 10, 12, 15, 20, 24, 30] as const} onChange={setFps} />
        <label className="voice-opt">
          <input type="checkbox" checked={loop} onChange={(e) => setLoop(e.target.checked)} />
          <span className="voice-opt__title">{t("studio.loop")}</span>
        </label>
      </div>
    </Studio>
  );
}

const FORMATS = ["m4a", "mp3", "wav"] as const;
type Format = (typeof FORMATS)[number];

/** Audio tools: even out loudness into a new file in ~/Movies/HAMZA. */
export function AudioPage() {
  const { t } = useI18n();
  const [format, setFormat] = useState<Format>("m4a");
  return (
    <Studio
      lead={t("studio.audioLead")}
      pickMessage={t("studio.pickAudio")}
      accept={(m) => m.hasAudio}
      capabilities={DESTINATIONS.audio.capabilities}
      run={(m) => ipc.mediaNormalize(m.path, format)}
    >
      <div className="studio__fields">
        <Choice label={t("studio.format")} value={format} options={FORMATS} onChange={setFormat} />
      </div>
    </Studio>
  );
}

/** Transcripts and subtitles: a picked file → SRT + text (+ MP4 with a subtitle track). */
export function VideoPage() {
  const { t, errorMessage } = useI18n();
  const [file, setFile] = useState<MediaInfoView | null>(null);
  const [localOnly, setLocalOnly] = useState(false);
  const [addTrack, setAddTrack] = useState(true);
  const [progress, setProgress] = useState<TranscribeProgressView | null>(null);
  const [busy, setBusy] = useState(false);
  const [files, setFiles] = useState<TranscriptFilesView | null>(null);
  const [error, setError] = useState<string | null>(null);

  const pick = () => {
    setError(null);
    setFiles(null);
    void ipc
      .mediaPick(t("studio.pickTranscript"))
      .then((m) => {
        if (m) setFile(m);
      })
      .catch((e: unknown) => setError(errorCode(e)));
  };
  const start = (m: MediaInfoView) => {
    setBusy(true);
    setError(null);
    setFiles(null);
    setProgress(null);
    void ipc
      .mediaTranscribe(m.path, localOnly, addTrack && m.hasVideo, setProgress)
      .then(setFiles)
      .catch((e: unknown) => setError(errorCode(e)))
      .finally(() => setBusy(false));
  };
  const reveal = (path: string) => {
    void ipc.mediaReveal(path).catch((e: unknown) => setError(errorCode(e)));
  };

  return (
    <div className="stack">
      <p className="page__lead">{t("studio.videoLead")}</p>
      {isTauri() && (
        <Card title={t("studio.file")}>
          <div className="provider__row">
            <Button variant={file ? "ghost" : "primary"} onClick={pick} disabled={busy}>
              {t(file ? "studio.pickOther" : "studio.pick")}
            </Button>
          </div>
          {file && (
            <div className="provider">
              <p className="provider__name">{file.name}</p>
              <p className="provider__meta">
                {[
                  file.durationSeconds !== null && t("studio.seconds", { n: file.durationSeconds.toFixed(1) }),
                  file.hasAudio ? t("studio.withSound") : t("studio.noSound"),
                ]
                  .filter(Boolean)
                  .join(" · ")}
              </p>
              {!file.hasAudio && (
                <p className="provider__result" role="alert">
                  {t("studio.wrongKind")}
                </p>
              )}
            </div>
          )}
          {file?.hasAudio && (
            <>
              <div className="studio__fields">
                <label className="voice-opt">
                  <input type="checkbox" checked={localOnly} onChange={(e) => setLocalOnly(e.target.checked)} disabled={busy} />
                  <span className="voice-opt__title">{t("studio.localOnly")}</span>
                  <span className="voice-opt__note">{t("studio.localOnlyNote")}</span>
                </label>
                {file.hasVideo && (
                  <label className="voice-opt">
                    <input type="checkbox" checked={addTrack} onChange={(e) => setAddTrack(e.target.checked)} disabled={busy} />
                    <span className="voice-opt__title">{t("studio.addTrack")}</span>
                    <span className="voice-opt__note">{t("studio.addTrackNote")}</span>
                  </label>
                )}
              </div>
              <div className="provider__row">
                {busy ? (
                  <Button variant="ghost" onClick={() => void ipc.mediaTranscribeCancel()}>
                    {t("studio.stop")}
                  </Button>
                ) : (
                  <Button variant="primary" onClick={() => start(file)}>
                    {t("studio.transcribe")}
                  </Button>
                )}
                {busy && progress && (
                  <span className="provider__meta" role="status">
                    {t("studio.parts", { done: progress.done, total: progress.total })}
                  </span>
                )}
              </div>
            </>
          )}
          {files && (
            <div className="provider" role="status">
              <p className="provider__result">{t("studio.transcribed", { cues: files.cues, characters: files.characters })}</p>
              <p className="memory__text">{files.preview}</p>
              <ul className="providers">
                {[files.srt, files.text, files.video].map(
                  (p) =>
                    p && (
                      <li key={p} className="provider__row">
                        <span className="provider__meta">{p}</span>
                        <Button variant="ghost" size="sm" onClick={() => reveal(p)}>
                          {t("studio.reveal")}
                        </Button>
                      </li>
                    ),
                )}
              </ul>
              {files.videoError && <p className="provider__meta">{t("studio.trackFailed")}</p>}
            </div>
          )}
          {error && (
            <p className="provider__result" role="alert">
              {errorMessage(error)}
            </p>
          )}
        </Card>
      )}
      <CapabilityPanel ids={DESTINATIONS.video.capabilities} />
    </div>
  );
}
