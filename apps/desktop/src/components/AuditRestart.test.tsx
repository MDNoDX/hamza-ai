import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  appInfo: vi.fn(),
  capabilities: vi.fn(),
  auditSummary: vi.fn(),
  auditRestart: vi.fn(),
}));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));

import { CoreProvider } from "../core";
import { I18nProvider, uz } from "../i18n";
import { AuditRestart } from "./AuditRestart";

const CUT = { records: 1, chain: { state: "truncated", anchored_seq: 9, last_seq: 1 }, recent: [] };
const show = (canRestart: boolean) => {
  mocks.appInfo.mockResolvedValue({});
  mocks.capabilities.mockResolvedValue([]);
  mocks.auditSummary.mockResolvedValue({ ...CUT, canRestart });
  render(
    <I18nProvider>
      <CoreProvider>
        <AuditRestart />
      </CoreProvider>
    </I18nProvider>,
  );
};

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

describe("AuditRestart", () => {
  it("starts a new log only when the owner presses the button, then disappears", async () => {
    show(true);
    const button = await screen.findByRole("button", { name: uz.audit.restart.action });
    expect(screen.getByText(uz.audit.restart.warning)).toBeTruthy();
    expect(mocks.auditRestart).not.toHaveBeenCalled();
    mocks.auditRestart.mockResolvedValue(null);
    mocks.auditSummary.mockResolvedValue({ ...CUT, chain: { state: "valid" }, canRestart: false });
    fireEvent.click(button);
    expect(mocks.auditRestart).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(screen.queryByRole("button")).toBeNull());
  });

  it("says why it was refused", async () => {
    show(true);
    mocks.auditRestart.mockRejectedValue({ code: "audit_not_new", message: "x" });
    fireEvent.click(await screen.findByRole("button"));
    expect((await screen.findByRole("alert")).textContent).toBe(uz.errors.audit_not_new);
  });

  it("offers nothing for a log that was already in use", async () => {
    show(false);
    await waitFor(() => expect(mocks.auditSummary).toHaveBeenCalled());
    await new Promise((r) => setTimeout(r, 0));
    expect(screen.queryByRole("button")).toBeNull();
  });
});
