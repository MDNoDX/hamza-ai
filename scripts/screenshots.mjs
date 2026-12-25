// Screenshots of the real interface for the README, with sample data instead of the Rust core.
//
//   pnpm --dir apps/desktop dev          (in another terminal)
//   node scripts/screenshots.mjs [--windows] [output folder]
//
// Needs Google Chrome. Nothing personal is read: every value below is made up.
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";

const args = process.argv.slice(2);
const WINDOWS = args.includes("--windows");
const OUT = args.find((a) => !a.startsWith("--")) ?? "docs/screenshots";
const URL = process.env.HAMZA_URL ?? "http://localhost:1420/";
const CHROME = process.env.CHROME ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const PORT = 9333;
const SIZE = { width: 1100, height: 760, deviceScaleFactor: 2, mobile: false };

/** Runs in the page before the app: answers the core's commands with sample data. */
function sampleCore() {
  const GB = 1024 ** 3;
  const now = Math.floor(Date.now() / 1000);
  const skill = (name, title, description) => ({
    name, title, titleEn: null, description, descriptionEn: null, triggers: [name], body: description, hash: "h",
    builtin: true, state: "on", errorCode: null,
  });
  const app = (pid, name, cpuPercent, gb) => ({
    pid, name, bundleId: `x.${pid}`, active: false, hidden: false, cpuPercent, memoryBytes: gb * GB, canQuit: true,
  });
  const answers = {
    app_info: { name: "HAMZA", version: "0.1.0", schemaVersion: 4, journalMode: "wal", fts5: true, dataDir: "" },
    capabilities: ["core.audit", "chat.local", "chat.cloud", "voice.live", "voice.mic", "skills.manage", "system.metrics",
      "system.processes", "mac.apps", "mac.open", "storage.scan", "storage.cleanup", "reminders.manage", "memory.manage",
      "documents.read", "web.read"].map((id) => ({
      id, title: id, description: id, risk: "READ_ONLY", network: "offline", status: { status: "available" },
    })),
    audit_summary: { records: 128, chain: { state: "valid" }, recent: [] },
    system_metrics: {
      cpuPercent: 14, cpuCores: 8, load: { one: 1.6, five: 1.8, fifteen: 1.9 }, memoryTotalBytes: 16 * GB,
      memoryAvailableBytes: 7.4 * GB, swapTotalBytes: 2 * GB, swapUsedBytes: 0.3 * GB, pressure: "normal",
      volume: { mountPoint: "/", totalBytes: 494 * GB, availableBytes: 212 * GB },
      battery: { percent: 86, charging: false, onAc: false, minutesRemaining: 412 }, uptimeSeconds: 187200,
    },
    processes_list: {
      apps: [app(1, "Safari", 6, 1.4), app(2, "Telegram", 1, 0.4), app(3, "Notes", 0, 0.2)],
      processes: [{ pid: 1, name: "Safari", cpuPercent: 6, memoryBytes: 1.4 * GB, mine: true }], totalProcesses: 412,
    },
    voice_settings: {
      asr: { provider: "gemini", model: "gemini-3.8-flash" }, options: [], wake: false, wakeAvailable: false,
      tts: { provider: "gemini", model: "gemini-3.8-flash-tts" }, ttsOptions: [],
    },
    skills_list: [
      skill("tarjimon", "Tarjimon", "Matnni oʻzbek, ingliz, rus va boshqa tillarga maʼnosini saqlab, tabiiy qilib tarjima qiladi."),
      skill("xat-yozuvchi", "Xat va xabar yozuvchi", "Rasmiy xat, elektron pochta, ariza va kundalik xabarlarni yozadi."),
      skill("kun-rejasi", "Kun rejasi", "Ishlarni tartiblab, vaqtga boʻlib, bajarsa boʻladigan reja tuzadi."),
      skill("ustoz", "Ustoz", "Murakkab mavzuni sodda tilda, misollar bilan tushuntiradi."),
      skill("ingliz-tili", "Ingliz tili mashqi", "Suhbat orqali ingliz tilini mashq qildiradi va xatolarni tuzatadi."),
    ],
    mic_start: { device: "AirPods", sampleRate: 48000, channels: 1 },
    providers_list: [], reminders_list: [], apps_installed: [], storage_scan: [], usage_recent: [], grants_list: [],
    routing_options: { freeOnly: true }, chat_warm: false, mic_stop: true, summon_watch: false,
    tasks_recent: [
      { id: 1, parentId: null, kind: "chat", title: "Ertangi yigʻilish uchun reja tuz", status: "succeeded",
        createdAt: now - 5400, finishedAt: now - 5380, errorCode: null, steps: [] },
    ],
    shell_options: { background: true, launchAtLogin: true, summon: "alt_space" },
    memory_overview: { enabled: true, cloud: false, items: [], suggestions: [] },
  };
  const reply =
    "Mana ertangi kun uchun qisqa reja:\n\n1. **09:00** — taqdimotni yakunlash\n2. **11:30** — mijoz bilan qoʻngʻiroq\n" +
    "3. **15:00** — hisobotni yuborish\n\nHar biridan 15 daqiqa oldin eslatib turaymi?";
  let next = 1;
  const chat = ({ onEvent }) => {
    const send = (events) => events.forEach((message, index) => window[`_${onEvent.id}`]({ index, message }));
    send([
      { event: "run_started", data: { runId: "r", provider: "gemini", model: "gemini-3.8-flash", local: false, taskId: null } },
      { event: "text_delta", data: { text: reply } },
      { event: "done", data: { stopReason: "end" } },
    ]);
    return { conversationId: "c", runId: "r", status: "succeeded" };
  };
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
    transformCallback: (f) => ((window[`_${next}`] = f), next++),
    unregisterCallback() {},
    convertFileSrc: (x) => x,
    invoke: async (command, a) => (command === "chat_send" ? chat(a) : (answers[command] ?? null)),
  };
}

const SHOTS = [
  { name: "home", hash: "#/home" },
  { name: "chat", hash: "#/ask", type: "Ertangi kunim uchun reja tuzib ber" },
  { name: "voice", hash: "#/voice" },
  { name: "skills", hash: "#/skills" },
  { name: "computer", hash: "#/mac" },
];

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const chrome = spawn(CHROME, [
  "--headless=new", `--remote-debugging-port=${PORT}`, `--user-data-dir=${mkdtempSync(path.join(os.tmpdir(), "hamza-shots-"))}`,
  "--no-first-run", "--use-angle=metal", "about:blank",
], { stdio: "ignore" });

try {
  let page;
  for (let i = 0; i < 50 && !page; i++) {
    await sleep(200);
    const list = await fetch(`http://127.0.0.1:${PORT}/json`).then((r) => r.json()).catch(() => []);
    page = list.find((t) => t.type === "page");
  }
  if (!page) throw new Error("Chrome did not start");
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r) => socket.addEventListener("open", r, { once: true }));
  let id = 0;
  const waiting = new Map();
  socket.addEventListener("message", ({ data }) => {
    const m = JSON.parse(data);
    waiting.get(m.id)?.(m);
    if (m.method === "Runtime.exceptionThrown") console.error("page error:", m.params.exceptionDetails.exception?.description);
  });
  const cdp = (method, params = {}) =>
    new Promise((resolve, reject) => {
      waiting.set(++id, (m) => (m.error ? reject(new Error(`${method}: ${m.error.message}`)) : resolve(m.result)));
      socket.send(JSON.stringify({ id, method, params }));
    });
  await cdp("Runtime.enable");
  await cdp("Page.enable");
  await cdp("Emulation.setDeviceMetricsOverride", SIZE);
  if (WINDOWS)
    await cdp("Emulation.setUserAgentOverride", { userAgent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/140.0" });
  await cdp("Page.addScriptToEvaluateOnNewDocument", { source: `(${sampleCore})()` });
  mkdirSync(OUT, { recursive: true });
  for (const shot of SHOTS) {
    await cdp("Page.navigate", { url: "about:blank" });
    await cdp("Page.navigate", { url: URL + shot.hash });
    await sleep(3000);
    if (shot.type) {
      await cdp("Runtime.evaluate", { expression: `document.querySelector("textarea").focus()` });
      await cdp("Input.insertText", { text: shot.type });
      await cdp("Input.dispatchKeyEvent", { type: "keyDown", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13, text: "\r" });
      await sleep(1500);
    }
    const { data } = await cdp("Page.captureScreenshot", { format: "webp", quality: 82 });
    const file = path.join(OUT, `${shot.name}.webp`);
    writeFileSync(file, Buffer.from(data, "base64"));
    console.log(file);
  }
  socket.close();
} finally {
  chrome.kill();
}
