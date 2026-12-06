import { cleanup, render, screen } from "@testing-library/react";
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

beforeEach(() => vi.resetAllMocks());
afterEach(cleanup);

describe("App", () => {
  it("shows a not-connected state outside Tauri and calls no commands", async () => {
    mocks.isTauri.mockReturnValue(false);
    render(<App />);
    expect(await screen.findByRole("region", { name: "Core not connected" })).toBeTruthy();
    expect(mocks.appInfo).not.toHaveBeenCalled();
  });

  it("renders core facts, audit log and registry statuses from IPC", async () => {
    mocks.isTauri.mockReturnValue(true);
    mocks.appInfo.mockResolvedValue({
      name: "HAMZA",
      version: "0.1.0",
      schemaVersion: 1,
      journalMode: "wal",
      fts5: true,
      dataDir: "/Users/test/Library/Application Support/ai.hamza.desktop",
    });
    mocks.capabilities.mockResolvedValue([
      {
        id: "chat.cloud",
        title: "Cloud chat",
        description: "Chat with a cloud model.",
        risk: "READ_ONLY",
        network: "required",
        status: { status: "planned", phase: 4, missing: ["anthropic API key"] },
      },
    ]);
    mocks.auditSummary.mockResolvedValue({
      records: 1,
      chain: { state: "valid" },
      recent: [{ seq: 1, ts: 1_700_000_000, capability: "core.start", risk: "READ_ONLY", decision: "auto", outcome: "started HAMZA 0.1.0" }],
    });

    render(<App />);
    expect(await screen.findByText("HAMZA 0.1.0")).toBeTruthy();
    expect(screen.getByText("WAL")).toBeTruthy();
    expect(screen.getByText("Chain verified")).toBeTruthy();
    expect(screen.getByText("core.start")).toBeTruthy();
    expect(screen.getByText("Planned · Phase 4")).toBeTruthy();
    expect(screen.getByText("Needs anthropic API key")).toBeTruthy();
    expect(screen.queryByText("Available")).toBeNull();
  });

  it("shows the core error message when a command fails", async () => {
    mocks.isTauri.mockReturnValue(true);
    mocks.appInfo.mockRejectedValue(new Error("database locked"));
    mocks.capabilities.mockResolvedValue([]);
    mocks.auditSummary.mockResolvedValue({ records: 0, chain: { state: "valid" }, recent: [] });
    render(<App />);
    expect((await screen.findByRole("alert")).textContent).toBe("database locked");
  });
});
