import { Button, Card, EmptyState, Skeleton } from "@hamza/ui";
import { useCallback, useEffect, useId, useState, type FormEvent } from "react";
import type { SkillView } from "@hamza/ipc-types";
import { setAskDraft } from "../ask/handoff";
import { errorCode } from "../core";
import { useI18n, type MessageKey } from "../i18n";
import { ipc, isTauri } from "../ipc";
import { hrefFor } from "../router";

type Load = { kind: "loading" } | { kind: "unavailable" } | { kind: "error"; code: string } | { kind: "ready"; skills: SkillView[] };

/** Skills (`skills.manage`): read, turn on or off, write, import and remove instructions. */
export function SkillsPage() {
  const { t, errorMessage } = useI18n();
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [error, setError] = useState<string | null>(null);
  const [form, setForm] = useState<SkillView | "new" | null>(null);
  const [imported, setImported] = useState(false);

  const show = useCallback((skills: SkillView[]) => setLoad({ kind: "ready", skills }), []);
  useEffect(() => {
    if (!isTauri()) {
      setLoad({ kind: "unavailable" });
      return;
    }
    ipc.skillsList().then(show, (e: unknown) => setLoad({ kind: "error", code: errorCode(e) }));
  }, [show]);

  /** Every change returns the new list. Resolves true when it worked. */
  const act = async (p: Promise<SkillView[] | null>) => {
    setError(null);
    setImported(false);
    try {
      const skills = await p;
      if (skills) show(skills);
      return skills !== null;
    } catch (e) {
      setError(errorCode(e));
      return false;
    }
  };

  if (load.kind === "loading") return <Skeleton lines={6} />;
  if (load.kind === "unavailable") {
    return (
      <EmptyState title={t("providers.unavailableTitle")} level={2}>
        <p>{t("providers.unavailableBody")}</p>
      </EmptyState>
    );
  }
  if (load.kind === "error") return <p role="alert">{errorMessage(load.code)}</p>;

  const own = load.skills.filter((s) => !s.builtin);
  const row = (s: SkillView) => (
    <SkillRow
      key={s.name}
      skill={s}
      onSet={(enabled) => void act(ipc.skillSetEnabled(s.name, enabled, s.hash))}
      onEdit={() => setForm(s)}
      onDelete={() => void act(ipc.skillDelete(s.name))}
    />
  );
  return (
    <div className="stack">
      <p className="page__lead">{t("skills.lead")}</p>
      <div className="setup__actions">
        <Button variant="primary" size="sm" onClick={() => setForm("new")}>
          {t("skills.create")}
        </Button>
        <Button
          variant="secondary"
          size="sm"
          onClick={() => void act(ipc.skillImport(t("skills.importPrompt"))).then((ok) => setImported(ok))}
        >
          {t("skills.import")}
        </Button>
      </div>
      {error && (
        <p className="provider__result" role="alert">
          {errorMessage(error)}
        </p>
      )}
      {imported && <p role="status">{t("skills.imported")}</p>}
      {form && (
        <SkillForm
          key={form === "new" ? "" : form.name}
          skill={form === "new" ? null : form}
          onSave={(req) => act(ipc.skillSave(req)).then((ok) => ok && setForm(null))}
          onCancel={() => setForm(null)}
        />
      )}
      <Card title={t("skills.own")}>
        {own.length === 0 ? <p className="provider__meta">{t("skills.ownEmpty")}</p> : <ul className="reminders">{own.map(row)}</ul>}
      </Card>
      <Card title={t("skills.builtin")}>
        <ul className="reminders">{load.skills.filter((s) => s.builtin).map(row)}</ul>
      </Card>
    </div>
  );
}

interface RowProps {
  skill: SkillView;
  onSet: (enabled: boolean) => void;
  onEdit: () => void;
  onDelete: () => void;
}

function SkillRow({ skill: s, onSet, onEdit, onDelete }: RowProps) {
  const { t, locale, errorMessage } = useI18n();
  const [open, setOpen] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const title = (locale === "en" && s.titleEn) || s.title;
  const review = s.state === "needs_review";
  return (
    <li className="reminder skill">
      <div className="reminder__main">
        <span className="reminder__title">{title}</span>
        <span className="provider__meta">{(locale === "en" && s.descriptionEn) || s.description}</span>
        {review && <span className="live__warn">{t("skills.needsReview")}</span>}
        {s.errorCode && <span className="live__warn">{errorMessage(s.errorCode)}</span>}
      </div>
      <div className="setup__actions">
        {(s.state === "on" || s.state === "off") && (
          <input
            type="checkbox"
            aria-label={t("skills.enable", { title })}
            checked={s.state === "on"}
            onChange={(e) => onSet(e.target.checked)}
          />
        )}
        {s.state === "on" && (
          <Button
            variant="secondary"
            size="sm"
            onClick={() => {
              setAskDraft(`/${s.name} `);
              window.location.hash = hrefFor("ask");
            }}
          >
            {t("skills.use")}
          </Button>
        )}
        {s.state !== "broken" && (
          <Button variant="ghost" size="sm" aria-expanded={open} onClick={() => setOpen(!open)}>
            {t(open ? "skills.hide" : "skills.show")}
          </Button>
        )}
        {!s.builtin && !confirming && (
          <>
            {s.state !== "broken" && (
              <Button variant="ghost" size="sm" onClick={onEdit}>
                {t("skills.edit")}
              </Button>
            )}
            <Button variant="ghost" size="sm" onClick={() => setConfirming(true)}>
              {t("skills.remove")}
            </Button>
          </>
        )}
        {confirming && (
          <>
            <Button variant="secondary" size="sm" onClick={onDelete}>
              {t("skills.confirmRemove")}
            </Button>
            <Button variant="ghost" size="sm" onClick={() => setConfirming(false)}>
              {t("skills.cancel")}
            </Button>
          </>
        )}
      </div>
      {open && (
        <div className="skill__text">
          <p className="provider__meta">
            <code>{`/${s.name}`}</code>{" "}
            {s.triggers.length > 0 && <span data-raw>{t("skills.triggers", { words: s.triggers.join(", ") })}</span>}
          </p>
          {/* The whole text: turning an imported skill on approves exactly this. */}
          <pre data-raw tabIndex={0}>
            {s.body}
          </pre>
          {review && (
            <Button variant="primary" size="sm" onClick={() => onSet(true)}>
              {t("skills.review")}
            </Button>
          )}
        </div>
      )}
    </li>
  );
}

const FIELDS = ["title", "name", "description", "triggers", "body"] as const;
type Values = Record<(typeof FIELDS)[number], string>;

/** "Mening uslubim" → "mening-uslubim". */
export function commandName(title: string): string {
  return title
    .toLowerCase()
    .replace(/[\u02bb\u02bc\u2018\u2019'`]/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .slice(0, 64)
    .replace(/^-+|-+$/g, "");
}

interface FormProps {
  skill: SkillView | null;
  onSave: (req: Parameters<typeof ipc.skillSave>[0]) => void;
  onCancel: () => void;
}

function SkillForm({ skill, onSave, onCancel }: FormProps) {
  const { t } = useI18n();
  const id = useId();
  const [v, setV] = useState<Values>({
    title: skill?.title ?? "",
    name: skill?.name ?? "",
    description: skill?.description ?? "",
    triggers: skill?.triggers.join(", ") ?? "",
    body: skill?.body ?? "",
  });
  const name = v.name || commandName(v.title);
  const submit = (e: FormEvent) => {
    e.preventDefault();
    onSave({ ...v, name, triggers: v.triggers.split(","), replace: skill !== null });
  };
  return (
    <Card title={t(skill ? "skills.edit" : "skills.create")}>
      <form className="skill-form" onSubmit={submit}>
        {FIELDS.map((f) => {
          const common = {
            id: `${id}-${f}`,
            value: f === "name" ? name : v[f],
            required: f !== "triggers",
            // The name is the skill's identity: another name is another skill.
            readOnly: f === "name" && skill !== null,
            onChange: (e: { target: { value: string } }) => setV({ ...v, [f]: e.target.value }),
          };
          return (
            <div key={f} className="skill-form__row">
              <label htmlFor={common.id}>{t(`skills.form.${f}` as MessageKey)}</label>
              {f === "body" ? <textarea rows={8} maxLength={12000} {...common} /> : <input type="text" {...common} />}
            </div>
          );
        })}
        <div className="setup__actions">
          <Button type="submit" variant="primary" size="sm">
            {t("skills.save")}
          </Button>
          <Button type="button" variant="ghost" size="sm" onClick={onCancel}>
            {t("skills.cancel")}
          </Button>
        </div>
      </form>
    </Card>
  );
}
