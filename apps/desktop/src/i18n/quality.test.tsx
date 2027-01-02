import { act, cleanup, render, screen } from "@testing-library/react";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import ts from "typescript";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  isTauri: vi.fn<() => boolean>(),
  appInfo: vi.fn(),
  capabilities: vi.fn(),
  auditSummary: vi.fn(),
}));
const PROVIDERS = [
  {
    id: "anthropic", displayName: "Anthropic", locality: "cloud", requiresKey: true, keyPresent: false, enabled: true,
    reachable: null, baseUrlVerified: true, custom: false, docsUrl: null, keyUrl: null, freeTier: null,
    models: [{ id: "claude-haiku-5-5", displayName: "Claude Haiku 5.5", toolCalling: true, contextWindow: 200000, inputPrice: 1, outputPrice: 5, installed: false }],
    monthlyBudgetUsdMicros: 5_000_000, monthSpendUsdMicros: 1234, monthUnknownCostRequests: 2, budgetState: "ok", usable: false, paused: "provider_auth",
  },
  {
    id: "ollama", displayName: "Ollama", locality: "local", requiresKey: false, keyPresent: false, enabled: true,
    reachable: true, baseUrlVerified: true, custom: false, docsUrl: null, keyUrl: null, freeTier: null,
    models: [{ id: "qwen3:8b", displayName: "Qwen3 8B", toolCalling: true, contextWindow: 40960, inputPrice: null, outputPrice: null, installed: true }],
    monthlyBudgetUsdMicros: null, monthSpendUsdMicros: 0, monthUnknownCostRequests: 0, budgetState: "none", usable: true, paused: null,
  },
  {
    id: "gemini", displayName: "Google Gemini", locality: "cloud", requiresKey: true, keyPresent: false, enabled: true,
    reachable: null, baseUrlVerified: true, custom: false, docsUrl: null, keyUrl: "https://aistudio.google.com/apikey",
    freeTier: { kind: "rate_limited", cardRequired: null, mayTrainOnData: true, limits: "Free tier on selected models.",
      sourceUrl: "https://aistudio.google.com/docs/pricing", asOf: "2026-12-08" },
    models: [], monthlyBudgetUsdMicros: null, monthSpendUsdMicros: 0, monthUnknownCostRequests: 0, budgetState: "none", usable: false, paused: null,
  },
  {
    id: "groq", displayName: "Groq", locality: "cloud", requiresKey: true, keyPresent: true, enabled: true,
    reachable: null, baseUrlVerified: false, custom: true, docsUrl: null, keyUrl: null, freeTier: null, models: [],
    monthlyBudgetUsdMicros: 1, monthSpendUsdMicros: 5, monthUnknownCostRequests: 0, budgetState: "exceeded", usable: false, paused: null,
  },
];
const GRANTS = [
  { id: 1, capability: "notes.create", scopeKind: "path_tree", scopeValue: "/Users/me/HAMZA/notes", maxRisk: "MODIFYING",
    origin: "user_approval", createdAt: 1_700_000_000, expiresAt: null },
  { id: 2, capability: "system.time", scopeKind: "any", scopeValue: null, maxRisk: "READ_ONLY",
    origin: "user_approval", createdAt: 1_700_000_000, expiresAt: 1_800_000_000 },
];
const USAGE = [
  { id: 2, ts: 1_700_000_100, provider: "ollama", model: "qwen3:8b", taskClass: "simple_chat", inputTokens: 120, outputTokens: 40,
    cachedInputTokens: null, cacheWriteTokens: null, costUsdMicros: 0, durationMs: 2300, firstTokenMs: 400, retries: 0,
    fallbackCount: 1, outcome: "ok", errorCode: null, taskId: 1 },
  { id: 1, ts: 1_700_000_000, provider: "anthropic", model: "claude-haiku-5-5", taskClass: "simple_chat", inputTokens: null,
    outputTokens: null, cachedInputTokens: null, cacheWriteTokens: null, costUsdMicros: null, durationMs: 300, firstTokenMs: null,
    retries: 0, fallbackCount: 0, outcome: "cancelled", errorCode: null, taskId: 1 },
];
// Task titles are the user's own text and stay as typed.
const TASKS = [
  { id: 1, parentId: null, kind: "chat", title: "salom", status: "succeeded", createdAt: 1_700_000_000, finishedAt: 1_700_000_010,
    errorCode: null, steps: [{ idx: 0, title: "vaqtni bilish", tool: "system_time", risk: "READ_ONLY", status: "succeeded" }] },
  { id: 2, parentId: null, kind: "chat", title: "eslatma", status: "failed", createdAt: 1_700_000_000, finishedAt: null,
    errorCode: "network", steps: [] },
];

vi.mock("../ipc", () => ({
  isTauri: mocks.isTauri,
  ipc: {
    processesList: () => Promise.resolve({ apps: [], processes: [], totalProcesses: 0 }),
    appsInstalled: () => Promise.resolve([]),
    activityList: () => Promise.resolve({ items: [], more: false }),
    permissionsStatus: () => Promise.resolve({ microphone: "unknown", screenRecording: "granted", fullDiskAccess: "not_granted" }),
    storageScan: () => Promise.resolve([]),
    appInfo: mocks.appInfo,
    capabilities: mocks.capabilities,
    auditSummary: mocks.auditSummary,
    providersList: () => Promise.resolve(PROVIDERS),
    routingOptions: () => Promise.resolve({ freeOnly: true }),
    webSearchStatus: () => Promise.resolve({ keySaved: false, used: 3, limit: 900, month: "2026-12" }),
    remindersList: () => Promise.resolve([]),
    remindersWatch: () => Promise.resolve(null),
    summonWatch: () => Promise.resolve(false),
    uiSessionLoad: () => Promise.resolve(null),
    uiSessionSave: () => Promise.resolve(null),
    shellOptions: () => Promise.resolve({ background: true, launchAtLogin: false, summon: "alt_space" }),
    shellSetTray: () => Promise.resolve(null),
    usageRecent: () => Promise.resolve(USAGE),
    tasksRecent: () => Promise.resolve(TASKS),
    grantsList: () => Promise.resolve(GRANTS),
    memoryOverview: () =>
      Promise.resolve({
        enabled: true,
        cloud: false,
        items: [
          { id: 2, kind: "project", text: "Tauri loyihasi", approved: false, fromAssistant: true, createdAt: 1765000000, updatedAt: 1765000000 },
          { id: 1, kind: "preference", text: "Javoblar qisqa", approved: true, fromAssistant: false, createdAt: 1765000000, updatedAt: 1765000000 },
        ],
      }),
    micStart: () => new Promise(() => undefined),
    voiceSettings: () =>
      Promise.resolve({
        asr: { provider: "gemini", model: "gemini-3.8-flash" },
        options: [
          {
            provider: "gemini",
            providerName: "Google Gemini (OpenAI-compatible)",
            model: "gemini-3.8-flash",
            modelName: "Gemini 3.8 Flash",
            cloud: true,
            keyPresent: false,
            mayTrainOnData: true,
          },
        ],
        wake: false,
        wakeAvailable: false,
        tts: null,
        ttsOptions: [
          {
            provider: "gemini",
            providerName: "Google Gemini (OpenAI-compatible)",
            model: "gemini-3.8-flash-tts",
            modelName: "Gemini 3.8 Flash TTS",
            cloud: true,
            keyPresent: false,
            mayTrainOnData: true,
          },
        ],
      }),
    voiceSpeakStop: () => Promise.resolve(true),
    voiceListenStop: () => Promise.resolve(true),
    skillsList: () =>
      Promise.resolve([
        {
          name: "tarjimon",
          title: "Tarjimon",
          titleEn: "Translator",
          description: "Matnni tarjima qiladi.",
          descriptionEn: "Translates.",
          triggers: ["tarjima"],
          body: "Work as a translator.",
          hash: "h",
          builtin: true,
          state: "on",
          errorCode: null,
        },
      ]),
    micStop: () => Promise.resolve(true),
  },
}));

import { App } from "../App";
import { ApprovalCard } from "../ask/ApprovalCard";
import { Composer } from "../ask/Composer";
import { MessageList } from "../ask/MessageList";
import { ALL_DESTINATIONS } from "../navigation";
import { CATALOGS, en, I18nProvider, placeholders, uz, type Locale, type Messages } from "./index";

/* ------------------------------------------------------------------ helpers */

function flatten(node: unknown, prefix = ""): Record<string, string> {
  const out: Record<string, string> = {};
  if (typeof node === "string") return { [prefix]: node };
  for (const [key, value] of Object.entries(node as Record<string, unknown>)) {
    Object.assign(out, flatten(value, prefix ? `${prefix}.${key}` : key));
  }
  return out;
}

// vitest runs with cwd = apps/desktop (jsdom has no file: import.meta.url).
const REPO = join(process.cwd(), "../..");
const CATALOG_RS = readFileSync(join(REPO, "crates/hamza-tools/src/catalog.rs"), "utf8");
const REGISTRY_IDS = [...CATALOG_RS.matchAll(/id: "([a-z0-9_.]+)"|planned\(\s*"([a-z0-9_.]+)"/g)].map(
  (m) => m[1] ?? m[2] ?? "",
);
// Added to the Rust catalog by the Phase 4 integrator; keys are pre-added here.
const EXTRA_IDS = ["system.time", "notes.create"];

const UZ = flatten(uz);
const EN = flatten(en);

/**
 * Terms that are legitimately identical in both languages (brand / technical terms, key names,
 * international words and the native language names). Extend deliberately.
 */
const ALLOW = [
  "HAMZA", "Ollama", "Anthropic", "API", "macOS", "Mac", "Keychain", "GIF", "ID", "URL", "JSON", "MCP", "CPU",
  "RAM", "GPU", "SQLite", "WAL", "FTS5",
  // Added for this UI: international words, key names, native language names, Intl zone labels.
  "AI", "Video", "Audio", "PDF", "DOCX", "XLSX", "PPTX", "Word", "Excel", "PowerPoint", "GB", "Enter", "Shift",
  "English", "Language", "Oʻzbekcha", "GMT", "UTC", "Disk", "ms", "MB",
  // The Finder folder name, shown as the Mac shows it (like Movies/HAMZA).
  "Documents",
];
const ALLOWED = new Set(ALLOW.map((w) => w.toLowerCase()));

const WORD = /[\p{L}\p{N}ʻʼ]+/gu;
const words = (text: string): string[] => (text.replace(/\{\w+\}/g, " ").match(WORD) ?? []).map((w) => w.toLowerCase());

/** Common English UI words that must never appear in Uzbek text. */
const ENGLISH_WORDS = new Set(
  `the and for with from not you your this that are was will can all any new now has have been being into onto
   about after before until again please settings setting cancel save error errors loading available unavailable
   planned permission permissions task tasks activity home ask open close delete remove add edit update refresh
   retry send message messages cloud local provider key keys status connected connecting disconnected connect
   offline online network needs need required optional risk low high impact modifies read only write failed failure
   success done stopped stop start running queued progress pending approve approval deny denied allow once undo
   undone cannot nothing something everything here there what when where which who why how show hide view details
   detail more less next previous back continue finish theme motion reduce follow keyboard shortcut shortcuts move
   between sections section page pages sidebar build version database schema journal mode folder file files registry
   capability capabilities working works work coming phase recent records record chain verified broken memory storage
   apps browser research voice live image documents projects skills integrations models studio core metrics
   unknown retry try check see skip content primary refresh connected data full search text enabled disabled yes
   no ok on off true false name title description language`
    .split(/\s+/)
    .filter(Boolean),
);

function englishWordsIn(text: string): string[] {
  return words(text).filter((w) => ENGLISH_WORDS.has(w) && !ALLOWED.has(w));
}

/* ------------------------------------------------------------ catalog rules */

describe("catalog integrity", () => {
  it("uz and en have identical key sets and no empty values", () => {
    expect(Object.keys(EN).sort()).toEqual(Object.keys(UZ).sort());
    for (const [key, value] of Object.entries(UZ)) expect(value.trim(), `uz ${key}`).not.toBe("");
    for (const [key, value] of Object.entries(EN)) expect(value.trim(), `en ${key}`).not.toBe("");
  });

  it("uses the same {param} placeholders in both languages", () => {
    for (const key of Object.keys(UZ)) {
      expect(placeholders(EN[key] ?? ""), key).toEqual(placeholders(UZ[key] ?? ""));
    }
  });

  it("has one/other for every plural pair", () => {
    for (const key of Object.keys(UZ)) {
      if (key.endsWith(".one")) expect(UZ[key.replace(/\.one$/, ".other")], key).toBeTruthy();
    }
  });

  it("covers every error code the core can send", () => {
    const codes = [
      "provider_auth", "provider_billing", "rate_limited", "network", "timeout", "cancelled", "invalid_request", "model_not_found",
      "provider_unavailable", "bad_response", "policy_denied", "approval_denied", "tool_failed", "tool_timeout",
      "invalid_plan", "budget_exceeded", "no_eligible_model", "keychain", "internal", "unknown", "busy",
      "test_unsupported", "open_failed", "mic_unavailable", "mic_denied", "mic_failed", "mic_off", "no_speech", "asr_off", "asr_cloud_blocked", "tts_off", "tts_cloud_blocked", "speaker_unavailable", "speaker_failed", "metrics_unavailable", "vad_failed", "memory_sensitive", "export_failed", "not_found", "not_bundled", "not_cleanable", "trash_failed", "app_protected", "app_quit_failed", "app_open_failed", "ffmpeg_missing", "media_invalid", "media_failed", "media_exists", "media_timeout", "reveal_failed", "dedupe_refused", "echo_ignored", "document_unsupported", "pdftotext_missing", "document_too_large", "document_failed", "document_timeout", "document_locked", "documents_none", "web_bad_url", "web_private", "web_not_found", "web_status", "web_unsupported", "web_redirects", "web_other_site", "web_search_no_key", "web_search_key", "web_search_credits", "web_search_rate", "web_search_budget", "web_search_query", "web_timeout", "web_failed", "reminder_title", "reminder_past", "reminder_far", "reminder_too_many", "reminder_secret", "reminder_not_found", "audit_not_new", "shortcut_taken", "wake_needs_local_asr", "skill_no_header", "skill_bad_name", "skill_empty", "skill_too_long", "skill_hidden_text", "skill_name_taken", "skill_not_found", "skill_changed", "skill_io",
    ];
    for (const code of codes) {
      expect(UZ[`errors.${code}`], code).toBeTruthy();
      expect(EN[`errors.${code}`], code).toBeTruthy();
    }
    expect(Object.keys(uz.errors).sort()).toEqual([...codes].sort());
  });
});

describe("Uzbek language quality", () => {
  it("never copies the English text unless it is only allow-listed terms, numbers or punctuation", () => {
    for (const [key, value] of Object.entries(UZ)) {
      if (value !== EN[key]) continue;
      const rest = words(value).filter((w) => !ALLOWED.has(w) && !/^\d+$/.test(w));
      expect(rest, `uz equals en for ${key}: "${value}"`).toEqual([]);
    }
  });

  it("contains no common English UI words (allow-list aware)", () => {
    for (const [key, value] of Object.entries(UZ)) {
      expect(englishWordsIn(value), `${key}: "${value}"`).toEqual([]);
    }
  });

  it("uses correct Uzbek Latin orthography (oʻ gʻ ʼ), never ASCII or typographic quotes", () => {
    for (const [key, value] of Object.entries(UZ)) {
      expect(value, `${key} has an ASCII apostrophe`).not.toContain("'");
      expect(value, `${key} has a backtick`).not.toContain("`");
      expect(value, `${key} has a typographic apostrophe`).not.toMatch(/[‘’´]/u);
      expect(value, `${key}: o/g followed by a quote`).not.toMatch(/[oOgG]['`‘’]/u);
      expect(value, `${key}: tutuq belgisi after o/g`).not.toMatch(/[oOgG]ʼ/u);
      expect(value, `${key}: oʻ/gʻ sign (U+02BB) not after o/g`).not.toMatch(/(?<![oOgG])ʻ/u);
    }
  });
});

describe("capability coverage", () => {
  const ids = REGISTRY_IDS;
  const extra = EXTRA_IDS;

  it("finds the registry ids", () => {
    expect(ids.length).toBeGreaterThanOrEqual(20);
  });

  it("every capability id has uz and en title and description", () => {
    for (const id of new Set([...ids, ...extra])) {
      for (const field of ["title", "description"]) {
        expect(UZ[`capabilities.${id}.${field}`], `uz ${id}.${field}`).toBeTruthy();
        expect(EN[`capabilities.${id}.${field}`], `en ${id}.${field}`).toBeTruthy();
      }
    }
  });

  it("every capabilities.* key belongs to a known id", () => {
    const known = new Set([...ids, ...extra]);
    for (const key of Object.keys(UZ)) {
      const m = /^capabilities\.(.+)\.(title|description|reason)$/.exec(key);
      if (m) expect(known, key).toContain(m[1]);
    }
  });
});

/* ------------------------------------------------------------ rendered text */

const CAP_IDS = [...new Set([...REGISTRY_IDS, ...EXTRA_IDS])];

const ENGLISH_BLOCKED_REASON = "Not usable within 16 GB of unified memory.";

function status(id: string, index: number) {
  if (id === "video.generate") return { status: "blocked", reason: ENGLISH_BLOCKED_REASON };
  if (["core.audit", "system.time", "notes.create", "voice.mic"].includes(id)) return { status: "available" };
  if (id === "chat.cloud") return { status: "missing", missing: [{ kind: "api_key", provider: "anthropic" }] };
  if (id === "chat.local") return { status: "missing", missing: [{ kind: "binary", name: "ollama" }] };
  if (id === "browser.research") return { status: "planned", phase: 6, missing: [{ kind: "worker", name: "node-playwright" }] };
  if (id === "models.manage") return { status: "planned", phase: 7, missing: [{ kind: "model", id: "qwen3:8b" }] };
  return { status: "planned", phase: 4 + (index % 6), missing: [] };
}

// Titles/descriptions are deliberately English: the UI must localize them by id.
const CAPS = CAP_IDS.map((id, i) => ({
  id,
  title: `The ${id} settings`,
  description: `Needs the ${id} permission and your approval.`,
  risk: (["READ_ONLY", "LOW", "MODIFYING", "HIGH_IMPACT"] as const)[i % 4],
  network: (["offline", "optional", "required"] as const)[i % 3],
  status: status(id, i),
}));

const AUDIT = {
  records: 2,
  chain: { state: "valid" },
  recent: [
    { seq: 2, ts: 1_700_000_100, capability: "core.start", risk: "READ_ONLY", decision: "auto", outcome: "started the app" },
    { seq: 1, ts: 1_700_000_000, capability: "core.start", risk: "READ_ONLY", decision: "auto", outcome: "opened the database" },
  ],
};

const INFO = { name: "HAMZA", version: "0.1.0", schemaVersion: 1, journalMode: "wal", fts5: true, dataDir: "/Users/test/data" };

/** Visible text plus accessible attributes, without raw technical data (code, pre, data-raw). */
function visibleText(): string {
  const parts: string[] = [];
  document.body.querySelectorAll<HTMLElement>("*").forEach((el) => {
    for (const attr of ["aria-label", "title", "placeholder", "alt"]) {
      const value = el.getAttribute(attr);
      if (value) parts.push(value);
    }
  });
  const clone = document.body.cloneNode(true) as HTMLElement;
  clone.querySelectorAll("code, pre, [data-raw], style, script").forEach((el) => el.remove());
  parts.push(clone.textContent ?? "");
  return parts.join("\n");
}

async function visit(hash: string): Promise<string> {
  await act(async () => {
    window.location.hash = hash;
    window.dispatchEvent(new HashChangeEvent("hashchange"));
  });
  return visibleText();
}

function expectNoEnglish(text: string, where: string, locale: Locale = "uz") {
  if (locale !== "uz") return;
  expect(englishWordsIn(text), where).toEqual([]);
}

beforeEach(() => {
  vi.resetAllMocks();
  window.localStorage.clear();
  window.location.hash = "";
});
afterEach(cleanup);

describe("rendered app in Uzbek", () => {
  const routes = [
    ...ALL_DESTINATIONS.map((d) => d.id as string),
    ...["models", "voice", "privacy", "about"].map((group) => `settings/${group}`),
  ];

  it("not connected: every route is free of English words", async () => {
    mocks.isTauri.mockReturnValue(false);
    render(<App />);
    await screen.findAllByText(uz.coreNotice.notConnectedTitle);
    for (const route of routes) expectNoEnglish(await visit(`#/${route}`), `not-connected ${route}`);
  });

  it("ready (every registry id, every status and dependency kind): every route is free of English words", async () => {
    mocks.isTauri.mockReturnValue(true);
    mocks.appInfo.mockResolvedValue(INFO);
    mocks.capabilities.mockResolvedValue(CAPS);
    mocks.auditSummary.mockResolvedValue(AUDIT);
    render(<App />);
    await screen.findByText(uz.core.noModel);
    for (const route of routes) {
      const text = await visit(`#/${route}`);
      expectNoEnglish(text, `ready ${route}`);
      // The sentinel English titles/descriptions from the core must never leak through.
      expect(text, `ready ${route}`).not.toMatch(/The [a-z.]+ settings/);
      expect(text, `ready ${route}`).not.toContain(ENGLISH_BLOCKED_REASON);
    }
  });

  it("loading and error states are localized too", async () => {
    mocks.isTauri.mockReturnValue(true);
    mocks.appInfo.mockReturnValue(new Promise(() => undefined));
    mocks.capabilities.mockReturnValue(new Promise(() => undefined));
    mocks.auditSummary.mockReturnValue(new Promise(() => undefined));
    const loading = render(<App />);
    for (const route of ["home", "activity", "ask", "settings", "storage"]) {
      expectNoEnglish(await visit(`#/${route}`), `loading ${route}`);
    }
    loading.unmount();

    window.location.hash = "";
    mocks.appInfo.mockRejectedValue(Object.assign(new Error("db locked"), { code: "keychain" }));
    mocks.capabilities.mockResolvedValue([]);
    mocks.auditSummary.mockResolvedValue(AUDIT);
    render(<App />);
    await screen.findAllByText(uz.core.error);
    for (const route of ["home", "activity", "ask", "settings", "storage"]) {
      const text = await visit(`#/${route}`);
      expectNoEnglish(text, `error ${route}`);
      expect(text).toContain(uz.errors.keychain);
    }
  });

  it("Ask components (composer, messages, approval card) are free of English words", () => {
    // The core's preview summary and reasons are English technical data: only targets and
    // details (verbatim, in <pre>) and reasons (in <code>) may show them.
    const request = {
      approvalId: "approval-1",
      tool: "unknown_tool",
      capability: "storage.cleanup",
      risk: "HIGH_IMPACT" as const,
      preview: { summary: "Delete the file", details: ["remove ~/a.dmg"], targets: ["~/a.dmg"] },
      reasons: ["high impact action needs approval"],
      canAlwaysAllow: false,
      stepIdx: 0,
    };
    render(
      <I18nProvider initialLocale="uz">
        <Composer disabledReason={uz.ask.noCore} />
        <MessageList
          messages={[
            { id: "u", role: "user", text: "salom", status: "complete" },
            { id: "a", role: "assistant", text: "", status: "streaming" },
            { id: "b", role: "assistant", text: "", status: "error", errorCode: "timeout" },
            { id: "c", role: "assistant", text: "", status: "cancelled" },
          ]}
        />
        <ApprovalCard request={request} onApprove={() => undefined} onDeny={() => undefined} />
      </I18nProvider>,
    );
    const text = visibleText();
    expectNoEnglish(text, "ask components");
    expect(text).toContain(uz.errors.timeout);
    expect(text).toContain(uz.capabilities.storage.cleanup.title);
  });
});

describe("provider settings, usage ledger and tasks", () => {
  it("render real provider/usage/task data in Uzbek without English words", async () => {
    mocks.isTauri.mockReturnValue(true);
    mocks.appInfo.mockResolvedValue(INFO);
    mocks.capabilities.mockResolvedValue(CAPS);
    mocks.auditSummary.mockResolvedValue(AUDIT);
    render(<App />);
    await screen.findByText(uz.core.noModel);
    await visit("#/settings/privacy");
    await screen.findByText(new RegExp(uz.grants.scopeAny));
    expectNoEnglish(visibleText(), "settings permissions");
    await visit("#/settings/models");
    await screen.findAllByText(uz.providers.state.noKey);
    await screen.findByText(uz.providers.free.rate_limited);
    await screen.findByText(uz.providers.freeTrains);
    await screen.findByText(uz.usage.outcome.cancelled);
    let text = visibleText();
    expectNoEnglish(text, "settings providers/usage");
    expect(text).toContain(uz.providers.state.budget);
    expect(text).toContain(uz.providers.keyStored);
    await visit("#/activity");
    await screen.findByText(uz.tasksView.status.failed);
    text = visibleText();
    expectNoEnglish(text, "activity tasks");
    expect(text).toContain(uz.errors.network);
  });
});

describe("rendered app in English", () => {
  it("renders English when asked, with no Uzbek orthography leaking in", async () => {
    window.localStorage.setItem("hamza.locale", "en");
    mocks.isTauri.mockReturnValue(true);
    mocks.appInfo.mockResolvedValue(INFO);
    mocks.capabilities.mockResolvedValue(CAPS);
    mocks.auditSummary.mockResolvedValue(AUDIT);
    render(<App />);
    await screen.findByText(en.core.noModel);
    for (const route of ["home", "ask", "settings", "settings/models", "settings/voice", "settings/about", "storage"]) {
      const text = await visit(`#/${route}`);
      expect(text.replace(en.language.uz, "")).not.toMatch(/[ʻʼ]/u);
    }
  });
});

/* ------------------------------------------------------------- static scan */

const ROOTS = [join(process.cwd(), "src"), join(REPO, "packages/ui/src")];

function sourceFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "node_modules" || name === "i18n" ? [] : sourceFiles(path);
    return path.endsWith(".tsx") && !path.endsWith(".test.tsx") ? [path] : [];
  });
}

const LABEL_ATTRS = new Set(["aria-label", "title", "placeholder", "alt", "aria-description", "aria-roledescription"]);

function offenders(path: string): string[] {
  const source = readFileSync(path, "utf8");
  const file = ts.createSourceFile(path, source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
  const found: string[] = [];
  const where = (node: ts.Node) => `${path}:${file.getLineAndCharacterOfPosition(node.getStart()).line + 1}`;
  const visit = (node: ts.Node) => {
    if (ts.isJsxText(node) && !node.containsOnlyTriviaWhiteSpaces && /\p{L}/u.test(node.text)) {
      found.push(`${where(node)} JSX text "${node.text.trim()}"`);
    }
    if (ts.isJsxAttribute(node) && LABEL_ATTRS.has(node.name.getText(file)) && node.initializer) {
      const init = node.initializer;
      const literal = ts.isStringLiteral(init)
        ? init
        : ts.isJsxExpression(init) && init.expression &&
            (ts.isStringLiteral(init.expression) || ts.isNoSubstitutionTemplateLiteral(init.expression))
          ? init.expression
          : null;
      if (literal && /\p{L}/u.test(literal.text)) found.push(`${where(node)} ${node.name.getText(file)}="${literal.text}"`);
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return found;
}

describe("no hard-coded user-visible strings", () => {
  it("finds the component sources", () => {
    expect(ROOTS.flatMap(sourceFiles).length).toBeGreaterThan(15);
  });

  it("JSX text and label attributes in app and ui components come from the catalog", () => {
    const all = ROOTS.flatMap(sourceFiles).flatMap(offenders);
    expect(all).toEqual([]);
  });

  it("the scanner itself flags a hard-coded literal", () => {
    const sample = ts.createSourceFile("x.tsx", `const a = <button aria-label="Save">Go</button>;`, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
    let flagged = 0;
    const walk = (n: ts.Node) => {
      if (ts.isJsxText(n) && /\p{L}/u.test(n.text)) flagged += 1;
      if (ts.isJsxAttribute(n) && n.name.getText(sample) === "aria-label") flagged += 1;
      ts.forEachChild(n, walk);
    };
    walk(sample);
    expect(flagged).toBe(2);
  });
});

// Keep the typed shape check honest at compile time.
export const _shape: Messages = CATALOGS.en;
