import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  isTauri: vi.fn<() => boolean>(),
  appInfo: vi.fn(),
  capabilities: vi.fn(),
  auditSummary: vi.fn(),
}));

vi.mock("./ipc", () => ({
  isTauri: mocks.isTauri,
  ipc: { appInfo: mocks.appInfo, capabilities: mocks.capabilities, auditSummary: mocks.auditSummary },
}));

import { App } from "./App";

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
    status: { status: "planned", phase: 4, missing: ["anthropic API key"] },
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
  window.location.hash = "";
});
afterEach(cleanup);

describe("App shell", () => {
  it("shows the 7 primary sections and only the current section's secondary pages", async () => {
    connected();
    render(<App />);
    const rail = screen.getByRole("navigation", { name: "Primary" });
    const links = within(rail).getAllByRole("link").filter((a) => a.classList.contains("rail__link"));
    expect(links.map((a) => a.textContent)).toEqual(["Home", "Ask", "Tasks", "Studio", "Mac", "Projects", "Settings"]);
    expect(within(rail).getByRole("link", { name: /Home/, current: "page" })).toBeTruthy();
    const tabs = screen.getByRole("navigation", { name: "Home pages" });
    expect(within(tabs).getAllByRole("link").map((a) => a.textContent)).toEqual(["Home", "Activity"]);
    expect(screen.queryByText("Storage")).toBeNull();

    await go("#/storage");
    expect(screen.getByRole("heading", { level: 1, name: "Storage" })).toBeTruthy();
    const macTabs = screen.getByRole("navigation", { name: "Mac pages" });
    expect(within(macTabs).getByRole("link", { name: "Storage", current: "page" })).toBeTruthy();
    expect(screen.queryByRole("navigation", { name: "Home pages" })).toBeNull();
  });

  it("hides secondary tabs for single-page sections", async () => {
    connected();
    render(<App />);
    await go("#/tasks");
    expect(screen.queryByRole("navigation", { name: "Tasks pages" })).toBeNull();
  });

  it("switches sections with ⌘ + number", async () => {
    connected();
    render(<App />);
    await act(async () => {
      fireEvent.keyDown(window, { key: "5", metaKey: true });
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    });
    expect(window.location.hash).toBe("#/mac");
    expect(screen.getByRole("heading", { level: 1, name: "Mac Control" })).toBeTruthy();
  });
});

describe("Home", () => {
  it("outside Tauri: real clock, honest not-connected states, no IPC calls", async () => {
    mocks.isTauri.mockReturnValue(false);
    render(<App />);
    expect((await screen.findAllByText("Core not connected")).length).toBeGreaterThan(0);
    expect(screen.getByText(/from your Mac's clock/)).toBeTruthy();
    expect(screen.getByText(new Date().getFullYear().toString(), { exact: false })).toBeTruthy();
    expect(mocks.appInfo).not.toHaveBeenCalled();
  });

  it("shows registry counts, audit data and no fabricated metrics", async () => {
    connected();
    render(<App />);
    expect(await screen.findByText("of 6 available")).toBeTruthy();
    expect(screen.getByRole("img", { name: "1 Available, 0 Not connected, 4 Planned, 1 Unavailable" })).toBeTruthy();
    expect(screen.getByText("Chain verified")).toBeTruthy();
    expect(screen.getByText("core.start")).toBeTruthy();
    expect(screen.getByText("HAMZA 0.1.0")).toBeTruthy();

    const metrics = screen.getByRole("region", { name: "Mac metrics" });
    expect(within(metrics).getByText("Planned · Phase 5")).toBeTruthy();
    expect(within(metrics).getByText(/no numbers are shown/)).toBeTruthy();
    expect(within(metrics).queryByText(/\d+\s?%/)).toBeNull();
    expect(within(metrics).queryByText(/GB/)).toBeNull();

    const roadmap = screen.getByRole("region", { name: "Coming next" });
    expect(within(roadmap).getByText("Phase 4")).toBeTruthy();
    expect(within(roadmap).getByText("Cloud chat · Local chat")).toBeTruthy();
    expect(within(roadmap).getByText("Unavailable")).toBeTruthy();
  });

  it("shows the core error message when a command fails", async () => {
    mocks.isTauri.mockReturnValue(true);
    mocks.appInfo.mockRejectedValue(new Error("database locked"));
    mocks.capabilities.mockResolvedValue([]);
    mocks.auditSummary.mockResolvedValue(AUDIT);
    render(<App />);
    expect((await screen.findAllByRole("alert"))[0]?.textContent).toBe("database locked");
  });
});

describe("Ask HAMZA", () => {
  it("is clearly not connected and cannot send", async () => {
    connected();
    render(<App />);
    await go("#/ask");
    expect(await screen.findByRole("heading", { name: "Chat is not connected yet" })).toBeTruthy();
    expect(screen.getByText("Not connected yet — Cloud chat: Planned · Phase 4 · Local chat: Planned · Phase 4.")).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Message"), { target: { value: "hello" } });
    expect((screen.getByRole("button", { name: "Send message" }) as HTMLButtonElement).disabled).toBe(true);
    expect(screen.queryByRole("log")).toBeNull();
  });
});

describe("Destination pages", () => {
  it("state the registry status and never claim availability", async () => {
    connected();
    render(<App />);
    await go("#/storage");
    expect(await screen.findByRole("heading", { level: 2, name: "Storage is planned for Phase 5" })).toBeTruthy();
    const panel = screen.getByRole("region", { name: "What powers this" });
    expect(within(panel).getByText("Storage scan")).toBeTruthy();
    // storage.cleanup is not in the mocked registry: shown as not registered, not available.
    expect(within(panel).getByText("storage.cleanup")).toBeTruthy();
    expect(within(panel).getByText("Not registered")).toBeTruthy();
    expect(within(panel).queryByText("Available")).toBeNull();
  });

  it("shows an unavailable capability as unavailable", async () => {
    connected();
    render(<App />);
    await go("#/video");
    expect(await screen.findByText("Local video generation")).toBeTruthy();
    expect(screen.getAllByText("Unavailable").length).toBeGreaterThan(0);
  });
});

describe("Settings", () => {
  it("lists the whole registry and offers a reduced-motion override", async () => {
    connected();
    render(<App />);
    await go("#/settings");
    const list = await screen.findByRole("list", { name: "All capabilities" });
    expect(within(list).getAllByRole("listitem").length).toBe(CAPS.length);
    const reduce = screen.getByRole("radio", { name: /Reduce motion/ });
    fireEvent.click(reduce);
    expect(document.documentElement.dataset.motion).toBe("reduce");
    fireEvent.click(screen.getByRole("radio", { name: /Follow macOS/ }));
    expect(document.documentElement.dataset.motion).toBeUndefined();
  });
});
