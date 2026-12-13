import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  processesList: vi.fn(),
  appQuit: vi.fn(),
}));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));
vi.mock("../components/CapabilityPanel", () => ({ CapabilityPanel: () => null }));

import { createI18n, I18nProvider, uz } from "../i18n";
import { AppsPage } from "./AppsPage";

afterEach(cleanup);
const { t } = createI18n("uz");

const view = {
  apps: [
    { pid: 501, name: "Editor", bundleId: "com.example.Editor", active: false, hidden: false, cpuPercent: 12.5, memoryBytes: 800_000_000, canQuit: true },
    { pid: 77, name: "Finder", bundleId: "com.apple.finder", active: true, hidden: false, cpuPercent: 0.1, memoryBytes: 90_000_000, canQuit: false },
  ],
  processes: [{ pid: 300, name: "kernel_task", cpuPercent: 5, memoryBytes: 10_000_000, mine: false }],
  totalProcesses: 412,
};

describe("AppsPage", () => {
  it("lists apps and processes and asks before quitting; protected apps have no button", async () => {
    mocks.processesList.mockResolvedValue(view);
    mocks.appQuit.mockResolvedValue(true);
    render(
      <I18nProvider>
        <AppsPage />
      </I18nProvider>,
    );
    expect(await screen.findByText("Editor")).toBeTruthy();
    expect(screen.getByText("Finder")).toBeTruthy();
    expect(screen.getByText("kernel_task")).toBeTruthy();
    const quit = screen.getAllByRole("button", { name: uz.appsView.quit });
    expect(quit).toHaveLength(1);
    fireEvent.click(quit[0]!);
    expect(mocks.appQuit).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: uz.appsView.confirm }));
    expect(mocks.appQuit).toHaveBeenCalledWith(501, "com.example.Editor");
    await waitFor(() => expect(screen.getByText(t("appsView.asked", { name: "Editor" }))).toBeTruthy());
  });

  it("explains a refused quit", async () => {
    mocks.processesList.mockResolvedValue(view);
    mocks.appQuit.mockRejectedValue({ code: "app_quit_failed", message: "gone" });
    render(
      <I18nProvider>
        <AppsPage />
      </I18nProvider>,
    );
    fireEvent.click(await screen.findByRole("button", { name: uz.appsView.quit }));
    fireEvent.click(screen.getByRole("button", { name: uz.appsView.confirm }));
    expect((await screen.findByRole("alert")).textContent).toBe(uz.errors.app_quit_failed);
  });
});
