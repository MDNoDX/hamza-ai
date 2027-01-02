import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

/** The core as a first-time user meets it: no key, no local model, until the test changes it. */
const core = vi.hoisted(() => ({
  cloudKey: false,
  paused: false,
  live: false,
  appInfo: vi.fn(),
  chatSend: vi.fn(),
  micStart: vi.fn(),
  permissionsOpen: vi.fn(),
  providerSetKey: vi.fn(),
  capabilities: vi.fn(),
}));

vi.mock("./ipc", () => {
  const answers: Record<string, unknown> = {
    auditSummary: { records: 1, chain: { state: "valid" }, recent: [], canRestart: false },
    routingOptions: { freeOnly: true },
    shellOptions: { background: true, launchAtLogin: false, summon: "alt_space", summonFailed: false },
    voiceSettings: { asr: null, options: [], wake: false, wakeAvailable: false, tts: null, ttsOptions: [] },
    memoryOverview: { enabled: true, cloud: false, items: [] },
    permissionsStatus: { microphone: "unknown", screenRecording: "unknown", fullDiskAccess: "unknown" },
    webSearchStatus: { keySaved: false, used: 0, limit: 900, month: "2027-01" },
    activityList: { items: [], more: false },
    processesList: { apps: [], processes: [], totalProcesses: 0 },
    uiSessionLoad: null,
    summonWatch: false,
  };
  const own: Record<string, unknown> = {
    appInfo: core.appInfo,
    chatSend: core.chatSend,
    micStart: core.micStart,
    permissionsOpen: core.permissionsOpen,
    providerSetKey: core.providerSetKey,
    capabilities: core.capabilities,
    providersList: () =>
      Promise.resolve([
        provider({ id: "ollama", displayName: "Ollama", locality: "local", requiresKey: false, reachable: false }),
        provider({
          id: "gemini", displayName: "Google Gemini", keyPresent: core.cloudKey,
          usable: core.cloudKey && !core.paused, paused: core.paused ? "provider_auth" : null,
        }),
      ]),
  };
  const provider = (over: object) => ({
    id: "x", displayName: "X", locality: "cloud", requiresKey: true, keyPresent: false, enabled: true, reachable: null,
    baseUrlVerified: true, custom: false, docsUrl: null, keyUrl: null, freeTier: null, models: [], monthlyBudgetUsdMicros: null,
    monthSpendUsdMicros: 0, monthUnknownCostRequests: 0, budgetState: "none", usable: false, paused: null, ...over,
  });
  return {
    isTauri: () => true,
    ipc: new Proxy({}, { get: (_t, name: string) => own[name] ?? (() => Promise.resolve(name in answers ? answers[name] : [])) }),
  };
});

import { App } from "./App";
import { createI18n, uz } from "./i18n";

const { t } = createI18n("uz");
const cap = (id: string, available: boolean) => ({
  id, title: id, description: id, risk: "READ_ONLY", network: "offline",
  status: available ? { status: "available" } : { status: "missing", missing: [] },
});

async function go(hash: string) {
  await act(async () => {
    window.location.hash = hash;
    window.dispatchEvent(new HashChangeEvent("hashchange"));
  });
}
const field = () => screen.findByLabelText(uz.composer.inputLabel) as Promise<HTMLTextAreaElement>;
async function ask(text: string) {
  const input = await field();
  fireEvent.change(input, { target: { value: text } });
  fireEvent.keyDown(input, { key: "Enter" });
}

beforeEach(() => {
  vi.resetAllMocks();
  Object.assign(core, { cloudKey: false, paused: false, live: false });
  core.appInfo.mockResolvedValue({ name: "HAMZA", version: "0.1.0", schemaVersion: 4, journalMode: "wal", fts5: true, dataDir: "/d" });
  core.capabilities.mockImplementation(() =>
    Promise.resolve([
      cap("core.audit", true), cap("chat.cloud", core.cloudKey), cap("chat.local", false), cap("voice.live", true),
      cap("documents.read", true), cap("reminders.manage", true), cap("storage.scan", true), cap("files.find", false),
    ]),
  );
  core.providerSetKey.mockImplementation(() => {
    core.cloudKey = true;
    return Promise.resolve(null);
  });
  core.permissionsOpen.mockResolvedValue(null);
  core.chatSend.mockReturnValue(new Promise(() => undefined));
  window.location.hash = "";
  window.localStorage.clear();
});
afterEach(cleanup);

describe("first launch, nothing can answer yet", () => {
  it("says so, leads with the setup and does not offer a conversation", async () => {
    render(<App />);
    const setup = await screen.findByRole("region", { name: uz.home.setup.title });
    expect(within(setup).getByRole("radio", { name: "English" })).toBeTruthy();
    expect(screen.getByRole("link", { name: uz.core.noModel })).toBeTruthy();
    expect(screen.queryByText(uz.orb.state.idle)).toBeNull();
    expect(screen.queryByRole("button", { name: uz.home.ask.voice })).toBeNull();
    expect(screen.queryByLabelText(uz.composer.inputLabel)).toBeNull();
    // What works without a model is offered, and what does not work is not called ready.
    const tools = screen.getByRole("region", { name: uz.home.tools.withoutModel });
    expect(within(tools).getByRole("link", { name: new RegExp(uz.destinations.documents.title) })).toBeTruthy();
    expect(within(within(tools).getByRole("link", { name: new RegExp(uz.destinations.files.title) })).getByText(uz.status.missing)).toBeTruthy();
  });

  it("writes a formal request without a model, sends nothing, and copies exactly what is shown", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: uz.ask.petition.open }));
    const form = screen.getByRole("region", { name: uz.ask.petition.open });
    const letter = within(form).getByRole("group", { name: uz.ask.petition.preview });
    expect(letter.textContent).toContain("Sabab: [sabab].");
    fireEvent.change(within(form).getByLabelText(uz.ask.petition.name.label), { target: { value: "Lola Rahimova" } });
    fireEvent.change(within(form).getByLabelText(uz.ask.petition.reason.label), { target: { value: "oilaviy sharoit" } });
    expect(letter.textContent).toContain("Lola Rahimovadan");
    expect(letter.textContent).not.toContain("[sabab]");
    fireEvent.click(within(form).getByRole("button", { name: uz.messages.copy }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(letter.textContent));
    expect(core.chatSend).not.toHaveBeenCalled();
  });

  it("a saved key opens the chat at once, without a manual refresh", async () => {
    render(<App />);
    await go("#/settings/models");
    const key = await screen.findByLabelText(t("providers.keyLabel", { provider: "Google Gemini" }));
    fireEvent.change(key, { target: { value: "sample" } });
    fireEvent.submit(key);
    expect(await screen.findByText(uz.core.modelCloud)).toBeTruthy();
    await go("#/ask");
    await ask("Salom");
    expect(core.chatSend).toHaveBeenCalledTimes(1);
  });

  it("coming back to the window after installing a model is noticed, and keeps the page", async () => {
    render(<App />);
    await go("#/ask");
    const input = await field();
    fireEvent.change(input, { target: { value: "yozib qoʻygan savolim" } });
    core.cloudKey = true;
    fireEvent(window, new Event("focus"));
    expect(await screen.findByText(uz.core.modelCloud)).toBeTruthy();
    expect((await field()).value).toBe("yozib qoʻygan savolim");
  });

  it("checking again with no change says that nothing was found", async () => {
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: uz.home.setup.recheck }));
    expect(await screen.findByText(uz.home.setup.stillNone)).toBeTruthy();
  });

  it("says before the download that a local model is weak in Uzbek", async () => {
    render(<App />);
    expect(await screen.findByText(uz.home.setup.localQuality)).toBeTruthy();
  });

  it("says it again in the chat only while the question stays on this computer", async () => {
    core.cloudKey = core.live = true;
    render(<App />);
    await go("#/ask");
    await field();
    expect(screen.queryByText(uz.ask.localQuality)).toBeNull();
    fireEvent.click(screen.getByLabelText(uz.ask.localOnly));
    expect(screen.getByText(uz.ask.localQuality)).toBeTruthy();
  });

  it("a rejected key is named instead of repeating the whole setup", async () => {
    Object.assign(core, { cloudKey: true, paused: true });
    render(<App />);
    expect(await screen.findByText(t("home.setup.paused", { provider: "Google Gemini" }))).toBeTruthy();
    expect(screen.queryByText(uz.home.setup.localTitle)).toBeNull();
  });
});

describe("with a model", () => {
  beforeEach(() => {
    core.cloudKey = true;
  });

  it("Home takes a question and shows the answer on the chat page", async () => {
    render(<App />);
    await ask("Ertaga nima qilay?");
    expect(core.chatSend.mock.calls[0]?.[0]).toMatchObject({ text: "Ertaga nima qilay?", localOnly: false });
    await act(async () => void window.dispatchEvent(new HashChangeEvent("hashchange")));
    expect(screen.getByRole("heading", { level: 1, name: uz.destinations.ask.title })).toBeTruthy();
    expect(screen.getByText("Ertaga nima qilay?")).toBeTruthy();
  });

  it("an example fills the field for editing, replaces another example, and is never sent by itself", async () => {
    render(<App />);
    const input = await field();
    fireEvent.click(screen.getByRole("button", { name: uz.ask.starters.plan.label }));
    expect(input.value).toBe(uz.ask.starters.plan.text);
    expect(document.activeElement).toBe(input);
    fireEvent.click(screen.getByRole("button", { name: uz.ask.starters.letter.label }));
    expect(input.value).toBe(uz.ask.starters.letter.text);
    fireEvent.change(input, { target: { value: "Oʻzim yozdim." } });
    fireEvent.click(screen.getByRole("button", { name: uz.ask.starters.plan.label }));
    expect(input.value).toBe(`Oʻzim yozdim. ${uz.ask.starters.plan.text}`);
    expect(core.chatSend).not.toHaveBeenCalled();
  });

  it("a failed answer can be tried again with the same words; a model problem leads to the model settings", async () => {
    core.chatSend.mockRejectedValueOnce(Object.assign(new Error("x"), { code: "network" }));
    core.chatSend.mockRejectedValueOnce(Object.assign(new Error("x"), { code: "provider_auth" }));
    render(<App />);
    await go("#/ask");
    await ask("Imtihonga reja tuz");
    const retry = await screen.findByRole("button", { name: uz.messages.retry });
    expect(screen.queryByRole("link", { name: uz.messages.fixModel })).toBeNull();
    fireEvent.click(retry);
    expect(core.chatSend.mock.calls.map((c) => (c[0] as { text: string }).text)).toEqual(["Imtihonga reja tuz", "Imtihonga reja tuz"]);
    const fix = await screen.findByRole("link", { name: uz.messages.fixModel });
    expect(fix.getAttribute("href")).toBe("#/settings/models");
    expect(screen.getAllByRole("button", { name: uz.messages.retry })).toHaveLength(1);
  });

  it("a refused microphone is explained on the chat page, with a way to the system setting", async () => {
    core.micStart.mockRejectedValue(Object.assign(new Error("denied"), { code: "mic_denied" }));
    render(<App />);
    await go("#/ask");
    await waitFor(() => expect(screen.getByRole("button", { name: uz.talk.start })).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: uz.talk.start }));
    expect((await screen.findByRole("alert")).textContent).toBe(uz.errors.mic_denied);
    fireEvent.click(screen.getByRole("button", { name: uz.mic.openSettings }));
    expect(core.permissionsOpen).toHaveBeenCalledWith("microphone");
  });

  it("a waiting approval is announced", async () => {
    core.chatSend.mockImplementation((_req: unknown, emit: (e: unknown) => void) => {
      emit({
        event: "approval_requested",
        data: {
          approvalId: "a", callId: "1", tool: "storage_trash", capability: "storage.cleanup", risk: "MODIFYING",
          preview: { summary: "", details: [], targets: [] }, reasons: [], canAlwaysAllow: false, taskId: null, stepIdx: null,
        },
      });
      return new Promise(() => undefined);
    });
    render(<App />);
    await go("#/ask");
    await ask("Savatga olib tashla");
    const said = await screen.findByText(t("ask.approvalWaiting", { tool: uz.tools.storage_trash }));
    expect(said.getAttribute("role")).toBe("status");
    expect(screen.getByRole("heading", { level: 2, name: uz.tools.storage_trash })).toBeTruthy();
  });
});

describe("Settings", () => {
  it("opens the asked group only, and starts with the language, not with technical data", async () => {
    render(<App />);
    await go("#/settings");
    const groups = await screen.findByRole("navigation", { name: uz.settings.groups.label });
    expect(within(groups).getByRole("link", { current: "page" }).textContent).toBe(uz.settings.groups.general);
    expect(screen.getByRole("radio", { name: "English" })).toBeTruthy();
    expect(screen.queryByText(uz.settings.build.schema)).toBeNull();
    await go("#/settings/models");
    expect(await screen.findByRole("region", { name: uz.providers.title })).toBeTruthy();
    expect(screen.queryByRole("radio", { name: "English" })).toBeNull();
    await go("#/settings/about");
    expect(await screen.findByText(uz.settings.build.schema)).toBeTruthy();
    await go("#/settings/nope");
    expect(screen.getByRole("radio", { name: "English" })).toBeTruthy();
  });
});

describe("when the core cannot be read", () => {
  it("Home says it once and can try again", async () => {
    core.appInfo.mockRejectedValueOnce(Object.assign(new Error("raw"), { code: "keychain" }));
    render(<App />);
    expect(await screen.findAllByText(uz.errors.keychain)).toHaveLength(1);
    fireEvent.click(screen.getByRole("button", { name: uz.coreNotice.retry }));
    expect(await screen.findByRole("region", { name: uz.home.setup.title })).toBeTruthy();
  });
});
