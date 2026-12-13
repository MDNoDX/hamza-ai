import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  permissionsStatus: vi.fn(),
  permissionsOpen: vi.fn(),
}));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));

import { I18nProvider, uz } from "../i18n";
import { PermissionsCard } from "./PermissionsCard";

afterEach(cleanup);

describe("PermissionsCard", () => {
  it("shows only what macOS lets HAMZA check and opens the right pane", async () => {
    mocks.permissionsStatus.mockResolvedValue({
      microphone: "unknown",
      screenRecording: "granted",
      fullDiskAccess: "not_granted",
    });
    mocks.permissionsOpen.mockResolvedValue(null);
    render(
      <I18nProvider>
        <PermissionsCard />
      </I18nProvider>,
    );
    const fda = (await screen.findByText(uz.permissions.items.full_disk_access.title)).closest("li")!;
    expect(within(fda).getByText(uz.permissions.state.not_granted)).toBeTruthy();
    const ax = screen.getByText(uz.permissions.items.accessibility.title).closest("li")!;
    // No silent check exists for Accessibility: no status is claimed.
    expect(within(ax).queryByText(uz.permissions.state.unknown)).toBeNull();
    expect(within(ax).queryByText(uz.permissions.state.granted)).toBeNull();
    fireEvent.click(within(fda).getByRole("button", { name: uz.permissions.open }));
    expect(mocks.permissionsOpen).toHaveBeenCalledWith("full_disk_access");
    fireEvent.click(screen.getByRole("button", { name: uz.permissions.refresh }));
    expect(mocks.permissionsStatus).toHaveBeenCalledTimes(2);
  });
});
