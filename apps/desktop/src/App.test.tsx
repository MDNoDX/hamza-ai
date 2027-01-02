import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  isTauri: vi.fn<() => boolean>(),
  appInfo: vi.fn(),
  capabilities: vi.fn(),
  auditSummary: vi.fn(),
  chatSend: vi.fn(),
  approvalRespond: vi.fn(),
  chatCancel: vi.fn(),
  micStart: vi.fn(),
  micStop: vi.fn(),
  voicePttStart: vi.fn(),
  voicePttStop: vi.fn(),
  voiceSettings: vi.fn(),
  voiceSetAsr: vi.fn(),
  voiceSpeak: vi.fn(),
  voiceSpeakStop: vi.fn(),
  voiceSpeakAppend: vi.fn(),
  systemMetrics: vi.fn(),
  voiceListenStart: vi.fn(),
  voiceListenStop: vi.fn(),
  uiSessionLoad: vi.fn(),
  chatReset: vi.fn(),
  chatWarm: vi.fn(),
  uiSessionSave: vi.fn(),
  summonCall: { current: (): void => undefined },
}));

vi.mock("./ipc", () => ({
  isTauri: mocks.isTauri,
  ipc: {
    appInfo: mocks.appInfo,
    capabilities: mocks.capabilities,
    auditSummary: mocks.auditSummary,
    chatSend: mocks.chatSend,
    chatCancel: mocks.chatCancel,
    chatPause: () => Promise.resolve(true),
    chatInstruct: () => Promise.resolve(true),
    chatReset: mocks.chatReset,
    chatWarm: mocks.chatWarm,
    approvalRespond: mocks.approvalRespond,
    providersList: () => Promise.resolve([]),
    routingOptions: () => Promise.resolve({ freeOnly: true }),
    webSearchStatus: () => Promise.resolve({ keySaved: false, used: 3, limit: 900, month: "2026-12" }),
    remindersList: () => Promise.resolve([]),
    remindersWatch: () => Promise.resolve(null),
    summonWatch: (cb: () => void) => {
      mocks.summonCall.current = cb;
      return Promise.resolve(false);
    },
    uiSessionLoad: mocks.uiSessionLoad,
    uiSessionSave: mocks.uiSessionSave,
    shellOptions: () => Promise.resolve({ background: true, launchAtLogin: false, summon: "alt_space" }),
    shellSetTray: () => Promise.resolve(null),
    usageRecent: () => Promise.resolve([]),
    tasksRecent: () => Promise.resolve([]),
    grantsList: () => Promise.resolve([]),
    micStart: mocks.micStart,
    micStop: mocks.micStop,
    voicePttStart: mocks.voicePttStart,
    voicePttStop: mocks.voicePttStop,
    voiceSettings: mocks.voiceSettings,
    voiceSetAsr: mocks.voiceSetAsr,
    voiceSpeak: mocks.voiceSpeak,
    voiceSpeakStop: mocks.voiceSpeakStop,
    voiceSpeakAppend: mocks.voiceSpeakAppend,
    systemMetrics: mocks.systemMetrics,
    processesList: () => Promise.resolve({ apps: [], processes: [], totalProcesses: 0 }),
    appsInstalled: () => Promise.resolve([]),
    activityList: () => Promise.resolve({ items: [], more: false }),
    permissionsStatus: () => Promise.resolve({ microphone: "unknown", screenRecording: "unknown", fullDiskAccess: "unknown" }),
    voiceListenStart: mocks.voiceListenStart,
    voiceListenStop: mocks.voiceListenStop,
    memoryOverview: () => Promise.resolve({ enabled: true, cloud: false, items: [] }),
  },
}));

import { App } from "./App";
import { createI18n, en, uz } from "./i18n";
import { voiceTrace } from "./voice/trace";
import { setAskDraft, takeAskDraft } from "./ask/handoff";

const { t } = createI18n("uz");
const plannedP = (n: number) => t("status.planned", { phase: n });

const INFO = {
  name: "HAMZA",
  version: "0.1.0",
  schemaVersion: 1,
  journalMode: "wal",
  fts5: true,
  dataDir: "/Users/test/Library/Application Support/ai.hamza.desktop",
};

const CAPS = [
  {
    id: "core.audit",
    title: "Audit log",
    description: "Append-only record.",
    risk: "READ_ONLY",
    network: "offline",
    status: { status: "available" },
  },
  {
    id: "chat.cloud",
    title: "Cloud chat",
    description: "Chat with a cloud model.",
    risk: "READ_ONLY",
    network: "required",
    status: { status: "planned", phase: 4, missing: [{ kind: "api_key", provider: "anthropic" }] },
  },
  {
    id: "chat.local",
    title: "Local chat",
    description: "Chat with a local model.",
    risk: "READ_ONLY",
    network: "offline",
    status: { status: "planned", phase: 4, missing: [] },
  },
  {
    id: "system.metrics",
    title: "Mac metrics",
    description: "CPU, memory pressure, swap, disk and battery.",
    risk: "READ_ONLY",
    network: "offline",
    status: { status: "planned", phase: 5, missing: [] },
  },
  {
    id: "storage.scan",
    title: "Storage scan",
    description: "Find what uses disk space.",
    risk: "READ_ONLY",
    network: "offline",
    status: { status: "planned", phase: 5, missing: [] },
  },
  {
    id: "video.generate",
    title: "Local video generation",
    description: "Text/image-to-video.",
    risk: "LOW",
    network: "offline",
    status: { status: "blocked", reason: "Not usable within 16 GB of unified memory." },
  },
];

const AUDIT = {
  records: 1,
  chain: { state: "valid" },
  recent: [
    { seq: 1, ts: 1_700_000_000, capability: "core.start", risk: "READ_ONLY", decision: "auto", outcome: "started HAMZA 0.1.0" },
  ],
};

function connected() {
  mocks.isTauri.mockReturnValue(true);
  mocks.appInfo.mockResolvedValue(INFO);
  mocks.capabilities.mockResolvedValue(CAPS);
  mocks.auditSummary.mockResolvedValue(AUDIT);
}

async function go(hash: string) {
  await act(async () => {
    window.location.hash = hash;
    window.dispatchEvent(new HashChangeEvent("hashchange"));
  });
}

beforeEach(() => {
  vi.resetAllMocks();
  mocks.micStop.mockResolvedValue(true);
  mocks.uiSessionLoad.mockResolvedValue(null);
  mocks.chatReset.mockResolvedValue(null);
  mocks.chatWarm.mockResolvedValue(false);
  mocks.uiSessionSave.mockResolvedValue(null);
  mocks.voiceSettings.mockResolvedValue({ asr: null, options: [], wake: false, wakeAvailable: false, tts: null, ttsOptions: [] });
  mocks.voiceSpeakStop.mockResolvedValue(true);
  mocks.voiceListenStop.mockResolvedValue(true);
  window.location.hash = "";
  window.localStorage.clear();
  voiceTrace.clear();
  document.documentElement.lang = "";
});
afterEach(cleanup);

describe("App shell", () => {
  it("shows the 7 primary sections and only the current section's secondary pages", async () => {
    connected();
    render(<App />);
    const rail = screen.getByRole("navigation", { name: uz.nav.primary });
    const links = within(rail).getAllByRole("link").filter((a) => a.classList.contains("rail__link"));
    expect(links.map((a) => a.textContent)).toEqual(Object.values(uz.nav.sections));
    expect(within(rail).getByRole("link", { name: new RegExp(uz.nav.sections.home), current: "page" })).toBeTruthy();
    const tabs = screen.getByRole("navigation", { name: t("nav.sectionPages", { section: uz.nav.sections.home }) });
    expect(within(tabs).getAllByRole("link").map((a) => a.textContent)).toEqual([uz.destinations.home.title, uz.destinations.activity.title]);
    expect(screen.queryByText(uz.destinations.storage.title)).toBeNull();

    await go("#/storage");
    expect(screen.getByRole("heading", { level: 1, name: uz.destinations.storage.title })).toBeTruthy();
    const macTabs = screen.getByRole("navigation", { name: t("nav.sectionPages", { section: uz.nav.sections.mac }) });
    expect(within(macTabs).getByRole("link", { name: uz.destinations.storage.title, current: "page" })).toBeTruthy();
    expect(screen.queryByRole("navigation", { name: t("nav.sectionPages", { section: uz.nav.sections.home }) })).toBeNull();
  });

  it("hides secondary tabs for single-page sections", async () => {
    connected();
    render(<App />);
    await go("#/reminders");
    expect(screen.queryByRole("navigation", { name: t("nav.sectionPages", { section: uz.nav.sections.tasks }) })).toBeNull();
  });

  it("switches sections with ⌘ + number", async () => {
    connected();
    render(<App />);
    await act(async () => {
      fireEvent.keyDown(window, { key: "5", metaKey: true });
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    });
    expect(window.location.hash).toBe("#/mac");
    expect(screen.getByRole("heading", { level: 1, name: uz.destinations.mac.title })).toBeTruthy();
  });
});

describe("Home", () => {
  it("outside Tauri: real clock, honest not-connected states, no IPC calls", async () => {
    mocks.isTauri.mockReturnValue(false);
    render(<App />);
    expect((await screen.findAllByText(uz.coreNotice.notConnectedTitle)).length).toBeGreaterThan(0);
    expect(screen.getByText(new Date().getFullYear().toString(), { exact: false })).toBeTruthy();
    expect(mocks.appInfo).not.toHaveBeenCalled();
  });

  it("shows audit data and no fabricated metrics; Settings counts the registry", async () => {
    connected();
    render(<App />);
    expect(await screen.findByText(uz.audit.chain.valid)).toBeTruthy();
    expect(screen.getByText("core.start")).toBeTruthy();

    const metrics = screen.getByRole("region", { name: uz.home.metrics.title });
    expect(within(metrics).getByText(plannedP(5))).toBeTruthy();
    expect(within(metrics).getByText(/raqamlar koʻrsatilmaydi/)).toBeTruthy();
    expect(within(metrics).queryByText(/\d+\s?%/)).toBeNull();
    expect(within(metrics).queryByText(/GB/)).toBeNull();

    await go("#/settings/about");
    expect(screen.getByText("HAMZA 0.1.0")).toBeTruthy();
    expect(screen.getByText(t("settings.registry.ofTotal", { total: 6 }))).toBeTruthy();
    expect(screen.getByRole("img", { name: [`1 ${uz.status.available}`, `0 ${uz.status.missing}`, `4 ${uz.status.plannedShort}`, `1 ${uz.status.blocked}`].join(", ") })).toBeTruthy();
    const roadmap = screen.getByRole("region", { name: uz.settings.roadmap.title });
    expect(within(roadmap).getByText(t("settings.roadmap.phase", { phase: 4 }))).toBeTruthy();
    expect(within(roadmap).getByText(`${uz.capabilities.chat.cloud.title}, ${uz.capabilities.chat.local.title}`)).toBeTruthy();
    expect(within(roadmap).getByText(uz.status.blocked)).toBeTruthy();
  });

  it("metrics: shows live readings from the core once the capability is available", async () => {
    connected();
    mocks.capabilities.mockResolvedValue(
      CAPS.map((c) => (c.id === "system.metrics" ? { ...c, status: { status: "available" } } : c)),
    );
    mocks.systemMetrics.mockResolvedValue({
      cpuPercent: 23.4,
      cpuCores: 10,
      load: { one: 2.5, five: 2, fifteen: 1.5 },
      memoryTotalBytes: 16 * 1024 ** 3,
      memoryAvailableBytes: 4 * 1024 ** 3,
      swapTotalBytes: 2 * 1024 ** 3,
      swapUsedBytes: 0,
      pressure: "warning",
      volume: { mountPoint: "/System/Volumes/Data", totalBytes: 500e9, availableBytes: 120e9 },
      battery: { percent: 8, charging: false, onAc: false, minutesRemaining: 35 },
      uptimeSeconds: 3600,
    });
    render(<App />);
    const metrics = await screen.findByRole("region", { name: uz.home.metrics.title });
    const cpu = await within(metrics).findByRole("meter", { name: uz.home.metrics.cpu });
    expect(cpu.getAttribute("aria-valuenow")).toBe("23");
    expect(within(metrics).getByText(t("home.metrics.memoryValue", { used: "12", total: "16" }))).toBeTruthy();
    expect(within(metrics).getByText(uz.home.metrics.pressure.warning)).toBeTruthy();
    expect(within(metrics).getByText(t("home.metrics.diskValue", { free: "120", total: "500" }))).toBeTruthy();
    expect(within(metrics).getByText(t("home.metrics.remaining", { hours: 0, minutes: "35" }))).toBeTruthy();
    const battery = within(metrics).getByRole("meter", { name: uz.home.metrics.battery });
    expect(battery.querySelector(".gauge__fill--danger")).toBeTruthy();
    expect(mocks.systemMetrics).toHaveBeenCalled();

    // The computer page shows the same readings and leads to the pages that act on them.
    act(() => {
      window.location.hash = "#/mac";
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    });
    expect(await screen.findByRole("meter", { name: uz.home.metrics.disk })).toBeTruthy();
    expect(screen.getByRole("link", { name: new RegExp(uz.destinations.storage.summary) }).getAttribute("href")).toContain("storage");
  });

  it("metrics: a desktop Mac says it has no battery and a failed read is shown", async () => {
    connected();
    mocks.capabilities.mockResolvedValue(
      CAPS.map((c) => (c.id === "system.metrics" ? { ...c, status: { status: "available" } } : c)),
    );
    mocks.systemMetrics.mockResolvedValueOnce({
      cpuPercent: null,
      cpuCores: 8,
      load: null,
      memoryTotalBytes: 8 * 1024 ** 3,
      memoryAvailableBytes: 6 * 1024 ** 3,
      swapTotalBytes: 0,
      swapUsedBytes: 0,
      pressure: null,
      volume: null,
      battery: null,
      uptimeSeconds: null,
    });
    render(<App />);
    const metrics = await screen.findByRole("region", { name: uz.home.metrics.title });
    expect(await within(metrics).findByText(uz.home.metrics.noBattery)).toBeTruthy();
    expect(within(metrics).getByText(uz.home.metrics.measuring)).toBeTruthy();
    expect(within(metrics).getByText(uz.home.metrics.notReported)).toBeTruthy();
    expect(within(metrics).queryByRole("meter", { name: uz.home.metrics.cpu })).toBeNull();
  });

  it("mic: listens only while the native mic is open and says when no sound arrives", async () => {
    connected();
    const MIC = {
      id: "voice.mic",
      title: "Microphone",
      description: "Listen.",
      risk: "LOW",
      network: "offline",
      status: { status: "available" },
    };
    mocks.capabilities.mockResolvedValue([...CAPS, MIC]);
    let emit: (e: unknown) => void = () => undefined;
    mocks.micStart.mockImplementation((onEvent: (e: unknown) => void) => {
      emit = onEvent;
      return Promise.resolve({ device: "MacBook Pro Microphone", sampleRate: 48000, channels: 1 });
    });
    render(<App />);
    await go("#/settings/voice");
    fireEvent.click(await screen.findByRole("button", { name: uz.mic.start }));
    expect(await screen.findByRole("meter", { name: uz.mic.level })).toBeTruthy();
    expect(screen.getByText("MacBook Pro Microphone")).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();

    const level = (silentInput: boolean) =>
      act(async () => emit({ event: "level", data: { level: 0, low: 0, mid: 0, high: 0, silentInput } }));
    await level(true);
    expect(screen.getByRole("alert").textContent).toBe(uz.mic.silent);
    await level(false);
    expect(screen.queryByRole("alert")).toBeNull();

    // The device dropped (sleep), then the native side reopened it on another device.
    await act(async () => emit({ event: "ended", data: { code: "mic_failed" } }));
    expect(screen.getByRole("alert")).toBeTruthy();
    await act(async () => emit({ event: "resumed", data: { device: "AirPods" } }));
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.getByText("AirPods")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: uz.mic.stop }));
    expect(await screen.findByRole("button", { name: uz.mic.start })).toBeTruthy();
    expect(mocks.micStop).toHaveBeenCalledTimes(1);

    // Left on by mistake: leaving the page closes it.
    fireEvent.click(screen.getByRole("button", { name: uz.mic.start }));
    await screen.findByRole("button", { name: uz.mic.stop });
    await go("#/home");
    expect(mocks.micStop).toHaveBeenCalledTimes(2);
  });

  it("mic: a denied permission is explained, not hidden", async () => {
    connected();
    mocks.capabilities.mockResolvedValue([
      ...CAPS,
      { id: "voice.mic", title: "Microphone", description: "", risk: "LOW", network: "offline", status: { status: "available" } },
    ]);
    mocks.micStart.mockRejectedValue(Object.assign(new Error("denied"), { code: "mic_denied" }));
    render(<App />);
    await go("#/settings/voice");
    fireEvent.click(await screen.findByRole("button", { name: uz.mic.start }));
    expect((await screen.findByRole("alert")).textContent).toBe(uz.errors.mic_denied);
    expect(screen.getByRole("button", { name: uz.mic.start })).toBeTruthy();
  });

  it("shows a localized message for the error code and the raw message only as detail", async () => {
    mocks.isTauri.mockReturnValue(true);
    mocks.appInfo.mockRejectedValue(Object.assign(new Error("database locked"), { code: "internal" }));
    mocks.capabilities.mockResolvedValue([]);
    mocks.auditSummary.mockResolvedValue(AUDIT);
    render(<App />);
    expect((await screen.findAllByRole("alert"))[0]?.textContent).toBe(uz.errors.internal);
    expect(screen.getAllByText("database locked").length).toBeGreaterThan(0);
  });
});

describe("Ask HAMZA", () => {
  it("is clearly not connected and cannot send", async () => {
    connected();
    render(<App />);
    await go("#/ask");
    expect(await screen.findByRole("region", { name: uz.home.setup.title })).toBeTruthy();
    expect(screen.getByText(uz.ask.noModel)).toBeTruthy();
    fireEvent.change(screen.getByLabelText(uz.composer.inputLabel), { target: { value: "hello" } });
    expect((screen.getByRole("button", { name: uz.composer.sendAria }) as HTMLButtonElement).disabled).toBe(true);
    expect(screen.queryByRole("log")).toBeNull();
  });
});

describe("Ask HAMZA with a connected model", () => {
  const ready = CAPS.map((c) => (c.id === "chat.local" ? { ...c, status: { status: "available" } } : c));

  it("push-to-talk: opens the mic, turns speech into text in the composer, never sends by itself", async () => {
    connected();
    mocks.capabilities.mockResolvedValue(ready);
    mocks.micStart.mockResolvedValue({ device: "MacBook Pro Microphone", sampleRate: 48000, channels: 1 });
    mocks.voicePttStart.mockResolvedValue(null);
    mocks.voicePttStop.mockResolvedValue({
      text: "Bugun nima rejalarim bor?",
      provider: "gemini",
      model: "gemini-3.8-flash",
      audioMs: 1800,
      asrMs: 900,
      truncated: false,
    });
    render(<App />);
    await go("#/ask");
    expect(await screen.findByRole("heading", { name: uz.ask.readyTitle })).toBeTruthy();
    const input = screen.getByLabelText(uz.composer.inputLabel) as HTMLTextAreaElement;
    fireEvent.change(input, { target: { value: "Salom." } });
    fireEvent.click(screen.getByRole("button", { name: uz.talk.start }));
    expect(await screen.findByRole("button", { name: uz.talk.stop })).toBeTruthy();
    expect(mocks.micStart).toHaveBeenCalledTimes(1);
    expect(mocks.voicePttStart).toHaveBeenCalledTimes(1);
    expect(screen.getByText(uz.orb.state.listening)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: uz.talk.stop }));
    expect(await screen.findByDisplayValue("Salom. Bugun nima rejalarim bor?")).toBeTruthy();
    expect(mocks.voicePttStop).toHaveBeenCalledWith(false);
    expect(mocks.chatSend).not.toHaveBeenCalled();
  });

  it("read-aloud starts while the reply streams and appends the rest", async () => {
    connected();
    mocks.capabilities.mockResolvedValue(ready);
    window.localStorage.setItem("hamza.autoRead", "1");
    mocks.voiceSettings.mockResolvedValue({
      asr: null,
      options: [],
      tts: { provider: "gemini", model: "gemini-3.8-flash-tts" },
      ttsOptions: [],
    });
    let emitChat: (e: unknown) => void = () => undefined;
    let finish: (v: unknown) => void = () => undefined;
    mocks.chatSend.mockImplementation((req: { runId: string }, onEvent: (e: unknown) => void) => {
      emitChat = onEvent;
      return new Promise((resolve) => {
        finish = () => resolve({ runId: req.runId, outcome: "ok", errorCode: null });
      });
    });
    mocks.voiceSpeak.mockResolvedValue({ provider: "gemini", model: "gemini-3.8-flash-tts", audioMs: 2000, ttsMs: 800, truncated: false, parts: 1 });
    mocks.voiceSpeakAppend.mockResolvedValue(true);
    render(<App />);
    await go("#/ask");
    expect(await screen.findByLabelText(uz.readAloud.auto)).toBeTruthy();
    const input = screen.getByLabelText(uz.composer.inputLabel);
    fireEvent.change(input, { target: { value: "Salom" } });
    fireEvent.keyDown(input, { key: "Enter" });
    const runId = (mocks.chatSend.mock.calls[0]?.[0] as { runId: string }).runId;
    const first = "Assalomu alaykum! Bugun sizga uchta narsani aytib beraman. ";
    await act(async () => {
      emitChat({ event: "run_started", data: { runId, provider: "ollama", model: "qwen3:8b", local: true, taskId: 1 } });
      emitChat({ event: "text_delta", data: { text: "Assalomu alaykum! Bugun" } });
    });
    expect(mocks.voiceSpeak).not.toHaveBeenCalled();
    await act(async () => emitChat({ event: "text_delta", data: { text: " sizga uchta narsani aytib beraman. Birinchi" } }));
    expect(mocks.voiceSpeak).toHaveBeenCalledWith(first.trimEnd(), false, expect.any(Function), true);
    await act(async () => emitChat({ event: "text_delta", data: { text: "si: havo. Ikkinchisi" } }));
    expect(mocks.voiceSpeakAppend).toHaveBeenCalledWith(" Birinchisi: havo.", false);
    await act(async () => {
      emitChat({ event: "text_delta", data: { text: ": suv." } });
      emitChat({ event: "done", data: { stopReason: "end_turn" } });
      finish(null);
    });
    await waitFor(() => expect(mocks.voiceSpeakAppend).toHaveBeenLastCalledWith(" Ikkinchisi: suv.", true));
    expect(mocks.voiceSpeak).toHaveBeenCalledTimes(1);
  });

  it("read-aloud: a finished reply is read automatically, the orb speaks with the audio, stop works", async () => {
    connected();
    mocks.capabilities.mockResolvedValue(ready);
    window.localStorage.setItem("hamza.autoRead", "1");
    mocks.voiceSettings.mockResolvedValue({
      asr: null,
      options: [],
      tts: { provider: "gemini", model: "gemini-3.8-flash-tts" },
      ttsOptions: [],
    });
    let emitChat: (e: unknown) => void = () => undefined;
    let finish: (v: unknown) => void = () => undefined;
    mocks.chatSend.mockImplementation((req: { runId: string }, onEvent: (e: unknown) => void) => {
      emitChat = onEvent;
      return new Promise((resolve) => {
        finish = () => resolve({ runId: req.runId, outcome: "ok", errorCode: null });
      });
    });
    let emitSpeech: (e: unknown) => void = () => undefined;
    mocks.voiceSpeak.mockImplementation((_text: string, _local: boolean, onEvent: (e: unknown) => void) => {
      emitSpeech = onEvent;
      return Promise.resolve({ provider: "gemini", model: "gemini-3.8-flash-tts", audioMs: 2000, ttsMs: 800, truncated: false });
    });
    render(<App />);
    await go("#/ask");
    expect(await screen.findByLabelText(uz.readAloud.auto)).toBeTruthy();
    const input = screen.getByLabelText(uz.composer.inputLabel);
    fireEvent.change(input, { target: { value: "Salom" } });
    fireEvent.keyDown(input, { key: "Enter" });
    const runId = (mocks.chatSend.mock.calls[0]?.[0] as { runId: string }).runId;
    await act(async () => {
      emitChat({ event: "run_started", data: { runId, provider: "ollama", model: "qwen3:8b", local: true, taskId: 1 } });
      emitChat({ event: "text_delta", data: { text: "Va alaykum assalom!" } });
      emitChat({ event: "done", data: { stopReason: "end_turn" } });
      finish(null);
    });
    await screen.findByRole("button", { name: uz.readAloud.stop });
    expect(mocks.voiceSpeak).toHaveBeenCalledWith("Va alaykum assalom!", false, expect.any(Function));
    await act(async () => emitSpeech({ event: "level", data: { level: 0.5, low: 0.4, mid: 0.3, high: 0.1 } }));
    expect(screen.getByText(uz.orb.state.speaking)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: uz.readAloud.stop }));
    expect(mocks.voiceSpeakStop).toHaveBeenCalled();
    expect(await screen.findByRole("button", { name: uz.readAloud.read })).toBeTruthy();
    expect(screen.getByText(uz.orb.state.idle)).toBeTruthy();
  });

  it("instant answer: labelled as answered without a model and read aloud like any reply", async () => {
    connected();
    mocks.capabilities.mockResolvedValue(ready);
    window.localStorage.setItem("hamza.autoRead", "1");
    mocks.voiceSettings.mockResolvedValue({
      asr: null,
      options: [],
      tts: { provider: "gemini", model: "gemini-3.8-flash-tts" },
      ttsOptions: [],
    });
    let emitChat: (e: unknown) => void = () => undefined;
    let finish: (v: unknown) => void = () => undefined;
    mocks.chatSend.mockImplementation((req: { runId: string }, onEvent: (e: unknown) => void) => {
      emitChat = onEvent;
      return new Promise((resolve) => {
        finish = () => resolve({ runId: req.runId, outcome: "ok", errorCode: null });
      });
    });
    mocks.voiceSpeak.mockImplementation(() => {
      return Promise.resolve({ provider: "gemini", model: "gemini-3.8-flash-tts", audioMs: 2000, ttsMs: 800, truncated: false });
    });
    render(<App />);
    await go("#/ask");
    expect(await screen.findByLabelText(uz.readAloud.auto)).toBeTruthy();
    const input = screen.getByLabelText(uz.composer.inputLabel);
    fireEvent.change(input, { target: { value: "Salom" } });
    fireEvent.keyDown(input, { key: "Enter" });
    const runId = (mocks.chatSend.mock.calls[0]?.[0] as { runId: string }).runId;
    await act(async () => {
      emitChat({ event: "run_started", data: { runId, provider: "hamza", model: "instant", local: true, taskId: 1 } });
      emitChat({ event: "text_delta", data: { text: "Soat 14:05." } });
      emitChat({ event: "done", data: { stopReason: "end_turn" } });
      finish(null);
    });
    expect(await screen.findByText(uz.ask.servedInstant)).toBeTruthy();
    expect(screen.queryByText(/instant/)).toBeNull();
    await screen.findByRole("button", { name: uz.readAloud.stop });
    expect(mocks.voiceSpeak).toHaveBeenCalledWith("Soat 14:05.", false, expect.any(Function));
  });

  it("voice round trip: auto-send, auto-read, Talk stops the reading, stage times in Settings", async () => {
    connected();
    mocks.capabilities.mockResolvedValue(ready);
    window.localStorage.setItem("hamza.autoRead", "1");
    window.localStorage.setItem("hamza.autoSend", "1");
    mocks.voiceSettings.mockResolvedValue({
      asr: { provider: "gemini", model: "gemini-3.8-flash" },
      options: [],
      tts: { provider: "gemini", model: "gemini-3.8-flash-tts" },
      ttsOptions: [],
    });
    mocks.micStart.mockResolvedValue({ device: "Mic", sampleRate: 48000, channels: 1 });
    mocks.voicePttStart.mockResolvedValue(null);
    mocks.voicePttStop.mockResolvedValue({
      text: "Salom Hamza",
      provider: "gemini",
      model: "gemini-3.8-flash",
      audioMs: 1200,
      asrMs: 700,
      truncated: false,
    });
    let emitChat: (e: unknown) => void = () => undefined;
    mocks.chatSend.mockImplementation((req: { runId: string }, onEvent: (e: unknown) => void) => {
      emitChat = onEvent;
      return Promise.resolve({ runId: req.runId, outcome: "ok", errorCode: null });
    });
    let emitSpeech: (e: unknown) => void = () => undefined;
    mocks.voiceSpeak.mockImplementation((_text: string, _local: boolean, onEvent: (e: unknown) => void) => {
      emitSpeech = onEvent;
      return Promise.resolve({ provider: "gemini", model: "gemini-3.8-flash-tts", audioMs: 2000, ttsMs: 600, truncated: false });
    });
    render(<App />);
    await go("#/ask");
    expect((await screen.findByLabelText(uz.talk.autoSend)) as HTMLInputElement).toHaveProperty("checked", true);
    fireEvent.click(screen.getByRole("button", { name: uz.talk.start }));
    fireEvent.click(await screen.findByRole("button", { name: uz.talk.stop }));
    await act(async () => undefined);
    expect(mocks.chatSend).toHaveBeenCalledTimes(1);
    const req = mocks.chatSend.mock.calls[0]?.[0] as { runId: string; text: string };
    expect(req.text).toBe("Salom Hamza");
    await act(async () => {
      emitChat({ event: "run_started", data: { runId: req.runId, provider: "ollama", model: "qwen3:8b", local: true, taskId: 1 } });
      emitChat({ event: "text_delta", data: { text: "Va alaykum assalom!" } });
      emitChat({ event: "done", data: { stopReason: "end_turn" } });
    });
    await screen.findByRole("button", { name: uz.readAloud.stop });
    await act(async () => emitSpeech({ event: "level", data: { level: 0.5, low: 0.4, mid: 0.3, high: 0.1 } }));
    // Barge-in by button: Talk stops the reading.
    fireEvent.click(screen.getByRole("button", { name: uz.talk.start }));
    expect(mocks.voiceSpeakStop).toHaveBeenCalled();
    fireEvent.click(await screen.findByRole("button", { name: uz.talk.stop }));

    await go("#/settings/about");
    const card = await screen.findByRole("table", { name: uz.latency.title });
    const rows = within(card).getAllByRole("row");
    expect(within(card).getByText(uz.latency.outcome.complete)).toBeTruthy();
    expect(within(rows[rows.length - 1] as HTMLElement).getByText(uz.latency.outcome.complete)).toBeTruthy();
    expect(within(card).getAllByText(t("latency.ms", { ms: createI18n("uz").formatNumber(1200) }).replace(/\s+/g, " ")).length).toBeGreaterThan(0);
  });

  it("hands-free: listens on the Mac, sends each finished turn, keeps listening after a failed one", async () => {
    connected();
    mocks.capabilities.mockResolvedValue([
      ...ready,
      { id: "voice.live", title: "Hands-free voice", description: "", risk: "LOW", network: "optional", status: { status: "available" } },
    ]);
    mocks.micStart.mockResolvedValue({ device: "Mic", sampleRate: 48000, channels: 1 });
    let emit: (e: unknown) => void = () => undefined;
    mocks.voiceListenStart.mockImplementation((_local: boolean, onEvent: (e: unknown) => void) => {
      emit = onEvent;
      return Promise.resolve(null);
    });
    mocks.chatSend.mockReturnValue(new Promise(() => undefined));
    render(<App />);
    await go("#/ask");
    fireEvent.click(await screen.findByRole("button", { name: uz.handsFree.toggle }));
    expect(await screen.findByText(uz.handsFree.listening)).toBeTruthy();
    expect(mocks.micStart).toHaveBeenCalledTimes(1);
    expect(mocks.voiceListenStart).toHaveBeenCalledWith(false, expect.any(Function));
    await act(async () => emit({ event: "speech_started" }));
    expect(screen.getByText(uz.handsFree.hearing)).toBeTruthy();
    await act(async () => emit({ event: "transcribing" }));
    await act(async () =>
      emit({
        event: "transcript",
        data: { text: "Bugun havo qanday?", provider: "gemini", model: "gemini-3.8-flash", audioMs: 1500, asrMs: 600, truncated: false },
      }),
    );
    expect(mocks.chatSend).toHaveBeenCalledTimes(1);
    expect((mocks.chatSend.mock.calls[0]?.[0] as { text: string }).text).toBe("Bugun havo qanday?");
    await act(async () => emit({ event: "failed", data: { code: "no_speech" } }));
    expect(screen.getByRole("alert").textContent).toBe(uz.errors.no_speech);
    expect(screen.getByText(uz.handsFree.listening)).toBeTruthy();
    // HAMZA heard its own reading: explained, nothing sent, still listening.
    await act(async () => emit({ event: "failed", data: { code: "echo_ignored" } }));
    expect(screen.getByRole("alert").textContent).toBe(uz.errors.echo_ignored);
    expect(mocks.chatSend).toHaveBeenCalledTimes(1);
    expect(screen.getByText(uz.handsFree.listening)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: uz.handsFree.toggle }));
    expect(mocks.voiceListenStop).toHaveBeenCalled();
    expect(screen.queryByText(uz.handsFree.listening)).toBeNull();
  });

  it("the call key opens Ask from another page, focuses the field and starts listening; the wake phrase is explained", async () => {
    connected();
    mocks.capabilities.mockResolvedValue([
      ...ready,
      { id: "voice.live", title: "Hands-free voice", description: "", risk: "LOW", network: "optional", status: { status: "available" } },
    ]);
    mocks.voiceSettings.mockResolvedValue({ asr: null, options: [], wake: true, wakeAvailable: true, tts: null, ttsOptions: [] });
    mocks.micStart.mockResolvedValue({ device: "Mic", sampleRate: 48000, channels: 1 });
    let emit: (e: unknown) => void = () => undefined;
    mocks.voiceListenStart.mockImplementation((_local: boolean, onEvent: (e: unknown) => void) => {
      emit = onEvent;
      return Promise.resolve(null);
    });
    render(<App />);
    await screen.findByText(uz.core.modelLocal);
    act(() => mocks.summonCall.current());
    expect(await screen.findByText(uz.handsFree.listeningWake)).toBeTruthy();
    expect(window.location.hash).toBe("#/ask");
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText(uz.composer.inputLabel)));
    expect(mocks.voiceListenStart).toHaveBeenCalledTimes(1);
    // Someone else's talk is dropped without an error; the bare name gets an answer.
    await act(async () => emit({ event: "transcribing" }));
    await act(async () => emit({ event: "ignored" }));
    expect(screen.queryByRole("alert")).toBeNull();
    await act(async () => emit({ event: "woke" }));
    expect(screen.getByText(uz.handsFree.woke)).toBeTruthy();
    expect(mocks.chatSend).not.toHaveBeenCalled();
    // Called again while listening: a fresh start.
    await act(async () => mocks.summonCall.current());
    await waitFor(() => expect(mocks.voiceListenStart).toHaveBeenCalledTimes(2));
  });

  it("a window opened again shows the conversation the core kept in memory", async () => {
    connected();
    mocks.capabilities.mockResolvedValue(ready);
    mocks.uiSessionLoad.mockResolvedValue(
      JSON.stringify({
        conversationId: "conv-kept",
        conversation: { messages: [{ id: "u1", role: "user", text: "Oldingi savolim", status: "complete" }] },
        lastModel: null,
        localOnly: true,
        model: null,
      }),
    );
    mocks.chatSend.mockReturnValue(new Promise(() => undefined));
    render(<App />);
    await go("#/ask");
    expect(await screen.findByText("Oldingi savolim")).toBeTruthy();
    fireEvent.change(screen.getByLabelText(uz.composer.inputLabel), { target: { value: "davomi" } });
    fireEvent.click(screen.getByRole("button", { name: uz.composer.sendAria }));
    expect(mocks.chatSend.mock.calls[0]?.[0]).toMatchObject({ conversationId: "conv-kept", localOnly: true });
  });

  it("a reopened window sends nothing before its local-only choice is back, and fails to the private side", async () => {
    connected();
    mocks.capabilities.mockResolvedValue(ready);
    let fail: (e: Error) => void = () => undefined;
    mocks.uiSessionLoad.mockReturnValue(new Promise((_, reject) => (fail = reject)));
    mocks.chatSend.mockReturnValue(new Promise(() => undefined));
    render(<App />);
    await go("#/ask");
    const input = await screen.findByLabelText(uz.composer.inputLabel);
    fireEvent.change(input, { target: { value: "maxfiy savol" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(mocks.chatSend).not.toHaveBeenCalled();
    expect(mocks.uiSessionSave).not.toHaveBeenCalled();
    await act(async () => fail(new Error("lost")));
    fireEvent.keyDown(input, { key: "Enter" });
    expect(mocks.chatSend.mock.calls[0]?.[0]).toMatchObject({ localOnly: true });
  });

  it("a conversation too long to keep is forgotten by the core too, never sent on unseen", async () => {
    connected();
    mocks.capabilities.mockResolvedValue(ready);
    mocks.uiSessionLoad.mockResolvedValue(
      JSON.stringify({ conversationId: "conv-old", conversation: { messages: [] }, lastModel: null, localOnly: false, model: null }),
    );
    mocks.chatSend.mockReturnValue(new Promise(() => undefined));
    render(<App />);
    await go("#/ask");
    const input = await screen.findByLabelText(uz.composer.inputLabel);
    await waitFor(() => expect(mocks.chatReset).toHaveBeenCalledWith("conv-old"));
    fireEvent.change(input, { target: { value: "yangi savol" } });
    fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(mocks.chatSend).toHaveBeenCalled());
    expect(JSON.stringify(mocks.chatSend.mock.calls[0])).not.toContain("conv-old");
  });

  it("text handed over by another page lands in the Ask field once and is not sent", async () => {
    connected();
    mocks.capabilities.mockResolvedValue(ready);
    setAskDraft("«a.pdf» hujjatini qisqacha xulosa qilib ber: /Users/me/a.pdf");
    render(<App />);
    await go("#/ask");
    const input = (await screen.findByLabelText(uz.composer.inputLabel)) as HTMLTextAreaElement;
    await waitFor(() => expect(input.value).toBe("«a.pdf» hujjatini qisqacha xulosa qilib ber: /Users/me/a.pdf"));
    expect(mocks.chatSend).not.toHaveBeenCalled();
    expect(takeAskDraft()).toBeNull();
  });

  describe("live conversation", () => {
    const LIVE_CAP = {
      id: "voice.live",
      title: "Hands-free voice",
      description: "",
      risk: "LOW",
      network: "optional",
      status: { status: "available" },
    };
    const VOICE = {
      asr: { provider: "gemini", model: "gemini-3.8-flash" },
      options: [],
      wake: false,
      wakeAvailable: false,
      tts: { provider: "gemini", model: "gemini-3.8-flash-tts" },
      ttsOptions: [],
    };
    let hear: (e: unknown) => void;
    let speech: (e: unknown) => void;
    let chats: { req: { runId: string; text: string; spoken: boolean }; emit: (e: unknown) => void }[];

    const say = (text: string) =>
      act(async () => {
        hear({ event: "speech_started" });
        hear({ event: "transcribing" });
        hear({ event: "transcript", data: { text, provider: "gemini", model: "m", audioMs: 900, asrMs: 300, truncated: false } });
      });

    beforeEach(() => {
      connected();
      mocks.capabilities.mockResolvedValue([...ready, LIVE_CAP]);
      mocks.voiceSettings.mockResolvedValue(VOICE);
      mocks.micStart.mockResolvedValue({ device: "AirPods", sampleRate: 48000, channels: 1 });
      mocks.voiceListenStart.mockImplementation((_local: boolean, onEvent: (e: unknown) => void) => {
        hear = onEvent;
        return Promise.resolve(null);
      });
      chats = [];
      mocks.chatSend.mockImplementation((req: { runId: string; text: string; spoken: boolean }, emit: (e: unknown) => void) => {
        chats.push({ req, emit });
        return new Promise(() => undefined);
      });
      mocks.voiceSpeak.mockImplementation((_t: string, _l: boolean, onEvent: (e: unknown) => void) => {
        speech = onEvent;
        return Promise.resolve({ provider: "gemini", model: "m", audioMs: 2000, ttsMs: 500, truncated: false });
      });
      mocks.voiceSpeakAppend.mockResolvedValue(true);
    });

    it("one press on Home: listens, sends the turn as spoken, reads the reply, listens again, closes the mic", async () => {
      render(<App />);
      fireEvent.click(await screen.findByRole("button", { name: uz.home.ask.voice }));
      expect(await screen.findByText(uz.live.state.listening)).toBeTruthy();
      expect(window.location.hash).toBe("#/voice");
      expect(mocks.voiceListenStart).toHaveBeenCalledTimes(1);
      expect(mocks.voiceListenStart).toHaveBeenCalledWith(false, expect.any(Function), true);
      await say("Soat nechchi?");
      expect(chats[0]?.req).toMatchObject({ text: "Soat nechchi?", spoken: true });
      expect(screen.getByText(uz.live.state.thinking)).toBeTruthy();
      await act(async () => {
        chats[0]?.emit({ event: "text_delta", data: { text: "Oʻn besh." } });
        chats[0]?.emit({ event: "done", data: { stopReason: "end_turn" } });
      });
      expect(mocks.voiceSpeak).toHaveBeenCalledTimes(1);
      expect(mocks.voiceSpeak.mock.calls[0]?.[0]).toBe("Oʻn besh.");
      expect(await screen.findByText(uz.live.state.speaking)).toBeTruthy();
      await act(async () => speech({ event: "finished", data: { interrupted: false } }));
      expect(screen.getByText(uz.live.state.listening)).toBeTruthy();
      fireEvent.click(screen.getByRole("button", { name: uz.live.end }));
      expect(mocks.voiceListenStop).toHaveBeenCalled();
      expect(mocks.micStop).toHaveBeenCalled();
      expect(screen.getByRole("button", { name: uz.live.start })).toBeTruthy();
    });

    it("speaking over an answer cancels it and the new words are sent; a stop word only stops", async () => {
      render(<App />);
      await go("#/voice");
      const start = await screen.findByRole("button", { name: uz.live.start });
      await waitFor(() => expect((start as HTMLButtonElement).disabled).toBe(false));
      fireEvent.click(start);
      await screen.findByText(uz.live.state.listening);
      await say("Menga ertak ayt");
      await say("Yoʻq, hazil ayt");
      expect(mocks.chatCancel).toHaveBeenCalledWith(chats[0]?.req.runId);
      expect(chats).toHaveLength(1);
      await act(async () => chats[0]?.emit({ event: "done", data: { stopReason: "cancelled" } }));
      expect(chats[1]?.req.text).toBe("Yoʻq, hazil ayt");
      mocks.chatCancel.mockClear();
      await say("Toʻxta!");
      expect(mocks.chatCancel).toHaveBeenCalledWith(chats[1]?.req.runId);
      await act(async () => chats[1]?.emit({ event: "done", data: { stopReason: "cancelled" } }));
      expect(chats).toHaveLength(2);
      expect(mocks.voiceSpeak).not.toHaveBeenCalled();
      await say("Suhbatni tugat");
      expect(chats).toHaveLength(2);
      expect(await screen.findByRole("button", { name: uz.live.start })).toBeTruthy();
    });

    it("the call key interrupts the reading; leaving the page closes the microphone", async () => {
      render(<App />);
      await screen.findByText(uz.core.modelLocal);
      act(() => mocks.summonCall.current());
      await screen.findByText(uz.live.state.listening);
      expect(window.location.hash).toBe("#/voice");
      await say("Salom");
      await act(async () => {
        chats[0]?.emit({ event: "text_delta", data: { text: "Salom!" } });
        chats[0]?.emit({ event: "done", data: { stopReason: "end_turn" } });
      });
      await screen.findByText(uz.live.state.speaking);
      mocks.voiceSpeakStop.mockClear();
      await act(async () => mocks.summonCall.current());
      await waitFor(() => expect(mocks.voiceSpeakStop).toHaveBeenCalled());
      expect(mocks.voiceListenStart).toHaveBeenCalledTimes(1);
      mocks.micStop.mockClear();
      await go("#/home");
      expect(mocks.micStop).toHaveBeenCalled();
    });

    it("ends by itself after three quiet minutes", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      try {
        render(<App />);
        fireEvent.click(await screen.findByRole("button", { name: uz.home.ask.voice }));
        await screen.findByText(uz.live.state.listening);
        await act(async () => undefined); // the timer starts in an effect after the text appears
        await act(async () => vi.advanceTimersByTime(3 * 60_000 + 10));
        expect(screen.getByText(uz.live.idleEnded)).toBeTruthy();
        expect(mocks.micStop).toHaveBeenCalled();
      } finally {
        vi.useRealTimers();
      }
    });

    it("without voice set up it offers the provider whose key is saved and says what leaves the Mac", async () => {
      const option = { providerName: "Google Gemini", cloud: true, keyPresent: true, mayTrainOnData: true };
      mocks.voiceSettings.mockResolvedValue({
        ...VOICE,
        asr: null,
        options: [
          { ...option, provider: "openai", model: "x", modelName: "X", keyPresent: false },
          { ...option, provider: "gemini", model: "gemini-3.8-flash", modelName: "Gemini 3.8 Flash" },
        ],
        ttsOptions: [{ ...option, provider: "gemini", model: "gemini-3.8-flash-tts", modelName: "Gemini TTS" }],
      });
      mocks.voiceSetAsr.mockResolvedValue(VOICE);
      render(<App />);
      await go("#/voice");
      expect(await screen.findByText(uz.live.setup.title)).toBeTruthy();
      expect(screen.getByText(uz.voice.trains)).toBeTruthy();
      fireEvent.click(screen.getByRole("button", { name: uz.live.setup.enable }));
      await waitFor(() => expect(mocks.voiceSetAsr).toHaveBeenCalledWith({ provider: "gemini", model: "gemini-3.8-flash" }));
      expect(await screen.findByText(uz.live.state.off)).toBeTruthy();
    });
  });

  it("hands-free is not offered when the registry does not list it as available", async () => {
    connected();
    mocks.capabilities.mockResolvedValue(ready);
    render(<App />);
    await go("#/ask");
    expect(await screen.findByRole("button", { name: uz.talk.start })).toBeTruthy();
    expect(screen.queryByRole("button", { name: uz.handsFree.toggle })).toBeNull();
  });

  it("push-to-talk: local-only mode is passed on and the refusal is explained", async () => {
    connected();
    mocks.capabilities.mockResolvedValue(ready);
    mocks.micStart.mockResolvedValue({ device: "Mic", sampleRate: 48000, channels: 1 });
    mocks.voicePttStart.mockResolvedValue(null);
    mocks.voicePttStop.mockRejectedValue(Object.assign(new Error("blocked"), { code: "asr_cloud_blocked" }));
    render(<App />);
    await go("#/ask");
    fireEvent.click(await screen.findByRole("button", { name: uz.talk.start }));
    fireEvent.click(await screen.findByRole("button", { name: uz.talk.stop }));
    expect((await screen.findByRole("alert")).textContent).toBe(uz.errors.asr_cloud_blocked);
    expect(screen.getByRole("button", { name: uz.talk.start })).toBeTruthy();
  });

  it("streams a reply, shows the approval card, answers it for this run and finishes", async () => {
    connected();
    mocks.capabilities.mockResolvedValue(ready);
    let emit: (e: unknown) => void = () => undefined;
    let finish: (v: unknown) => void = () => undefined;
    mocks.chatSend.mockImplementation((req: { runId: string }, onEvent: (e: unknown) => void) => {
      emit = onEvent;
      return new Promise((resolve) => {
        finish = () => resolve({ runId: req.runId, outcome: "ok", errorCode: null });
      });
    });
    mocks.approvalRespond.mockResolvedValue(true);
    render(<App />);
    await go("#/ask");
    expect(await screen.findByRole("heading", { name: uz.ask.readyTitle })).toBeTruthy();
    const input = screen.getByLabelText(uz.composer.inputLabel);
    fireEvent.change(input, { target: { value: "Soat necha?" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(mocks.chatSend).toHaveBeenCalledTimes(1);
    const req = mocks.chatSend.mock.calls[0]?.[0] as { runId: string; locale: string; localOnly: boolean };
    expect(req.locale).toBe("uz");

    await act(async () => {
      emit({ event: "run_started", data: { runId: req.runId, provider: "ollama", model: "qwen3:8b", local: true, taskId: 1 } });
      emit({ event: "tool_proposed", data: { callId: "c1", tool: "system_time", capability: "system.time", risk: "READ_ONLY", taskId: 1, stepIdx: null } });
      emit({
        event: "approval_requested",
        data: {
          approvalId: "approval-7", callId: "c1", tool: "system_time", capability: "system.time", risk: "READ_ONLY",
          preview: { summary: "Read the clock", details: [], targets: [] }, reasons: ["no grant"], canAlwaysAllow: true,
          taskId: 1, stepIdx: null,
        },
      });
    });
    expect(screen.getByText(t("ask.servedLocal", { model: "qwen3:8b" }))).toBeTruthy();
    expect(screen.getByRole("button", { name: uz.ask.stop })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: uz.approval.approveOnce }));
    expect(mocks.approvalRespond).toHaveBeenCalledWith(req.runId, "approval-7", true, false);

    await act(async () => {
      emit({ event: "approval_resolved", data: { approvalId: "approval-7", approved: true, alwaysAllow: false } });
      emit({ event: "tool_started", data: { callId: "c1", tool: "system_time" } });
      emit({ event: "tool_finished", data: { callId: "c1", tool: "system_time", ok: true, summary: "12:00", errorCode: null } });
      emit({ event: "text_delta", data: { text: "Soat 12:00." } });
      emit({ event: "done", data: { stopReason: "end_turn" } });
      finish(null);
    });
    expect(screen.queryByRole("button", { name: uz.approval.approveOnce })).toBeNull();
    expect(screen.getByText("Soat 12:00.")).toBeTruthy();
    expect(screen.queryByRole("button", { name: uz.ask.stop })).toBeNull();
  });

  it("stop cancels the run and a typed error is shown in Uzbek", async () => {
    connected();
    mocks.capabilities.mockResolvedValue(ready);
    let emit: (e: unknown) => void = () => undefined;
    mocks.chatSend.mockImplementation((_req: unknown, onEvent: (e: unknown) => void) => {
      emit = onEvent;
      return new Promise(() => undefined);
    });
    mocks.chatCancel.mockResolvedValue(true);
    render(<App />);
    await go("#/ask");
    await screen.findByRole("heading", { name: uz.ask.readyTitle });
    const input = screen.getByLabelText(uz.composer.inputLabel);
    fireEvent.change(input, { target: { value: "Uzun javob" } });
    fireEvent.keyDown(input, { key: "Enter" });
    const req = mocks.chatSend.mock.calls[0]?.[0] as { runId: string };
    fireEvent.click(await screen.findByRole("button", { name: uz.ask.stop }));
    expect(mocks.chatCancel).toHaveBeenCalledWith(req.runId);
    await act(async () => {
      emit({ event: "error", data: { code: "cancelled", message: "cancelled" } });
      emit({ event: "done", data: { stopReason: "cancelled" } });
    });
    expect(screen.getByText(uz.messages.stopped)).toBeTruthy();

    mocks.chatSend.mockRejectedValue(Object.assign(new Error("no model"), { code: "no_eligible_model" }));
    fireEvent.change(input, { target: { value: "Yana" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(await screen.findByText(t("messages.failed", { error: uz.errors.no_eligible_model }))).toBeTruthy();
  });
});

describe("Destination pages", () => {
  it("state the registry status and never claim availability", async () => {
    connected();
    render(<App />);
    await go("#/mac");
    expect(await screen.findByRole("heading", { level: 2, name: t("destinationPage.plannedTitle", { name: uz.destinations.mac.title, phase: 5 }) })).toBeTruthy();
    const panel = screen.getByRole("region", { name: uz.destinationPage.panelTitle });
    expect(within(panel).getByText(uz.capabilities.system.metrics.title)).toBeTruthy();
    expect(within(panel).queryByText(uz.status.available)).toBeNull();
  });

  it("shows an unavailable capability as unavailable", async () => {
    connected();
    render(<App />);
    await go("#/video");
    expect(await screen.findByText(uz.capabilities.video.generate.title)).toBeTruthy();
    expect(screen.getAllByText(uz.status.blocked).length).toBeGreaterThan(0);
  });
});

describe("Settings", () => {
  it("lists the whole registry and offers a reduced-motion override", async () => {
    connected();
    render(<App />);
    await go("#/settings/about");
    const list = await screen.findByRole("list", { name: uz.settings.registry.listLabel });
    expect(within(list).getAllByRole("listitem").length).toBe(CAPS.length);
    await go("#/settings");
    const reduce = screen.getByRole("radio", { name: new RegExp(uz.settings.motion.reduceLabel) });
    fireEvent.click(reduce);
    expect(document.documentElement.dataset.motion).toBe("reduce");
    fireEvent.click(screen.getByRole("radio", { name: new RegExp(uz.settings.motion.systemLabel) }));
    expect(document.documentElement.dataset.motion).toBeUndefined();
  });
});

describe("Language", () => {
  it("defaults to Uzbek on a fresh profile and sets <html lang>", async () => {
    connected();
    render(<App />);
    await screen.findByText(uz.core.noModel);
    expect(document.documentElement.lang).toBe("uz");
  });

  it("switches uz -> en -> uz from Settings, persists the choice and re-renders at once", async () => {
    connected();
    render(<App />);
    await go("#/settings");
    expect(await screen.findByRole("heading", { level: 1, name: uz.destinations.settings.title })).toBeTruthy();

    fireEvent.click(screen.getByRole("radio", { name: "English" }));
    expect(screen.getByRole("heading", { level: 1, name: en.destinations.settings.title })).toBeTruthy();
    expect(screen.getByRole("navigation", { name: en.nav.primary })).toBeTruthy();
    expect(document.documentElement.lang).toBe("en");
    expect(window.localStorage.getItem("hamza.locale")).toBe("en");
    // Capability text comes from the catalog by id, so the registry reads English too.
    await go("#/settings/about");
    const list = screen.getByRole("list", { name: en.settings.registry.listLabel });
    expect(within(list).getAllByText(en.capabilities.video.generate.title).length).toBeGreaterThan(0);

    await go("#/settings");
    fireEvent.click(screen.getByRole("radio", { name: new RegExp(uz.language.uz) }));
    expect(screen.getByRole("heading", { level: 1, name: uz.destinations.settings.title })).toBeTruthy();
    expect(document.documentElement.lang).toBe("uz");
    expect(window.localStorage.getItem("hamza.locale")).toBe("uz");
  });

  it("starts in the stored locale", async () => {
    window.localStorage.setItem("hamza.locale", "en");
    connected();
    render(<App />);
    expect(await screen.findByText(en.core.noModel)).toBeTruthy();
    expect(document.documentElement.lang).toBe("en");
  });
});
