import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  storageScan: vi.fn(),
  storageTrash: vi.fn(),
}));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));
vi.mock("../components/CapabilityPanel", () => ({ CapabilityPanel: () => null }));

import { I18nProvider, uz } from "../i18n";
import { StoragePage } from "./StoragePage";

afterEach(cleanup);

const areas = [
  {
    id: "downloads",
    path: "/Users/me/Downloads",
    bytes: 3_000_000_000,
    cleanable: true,
    partial: false,
    top: [{ path: "/Users/me/Downloads/big.dmg", name: "big.dmg", bytes: 2_500_000_000, isDir: false, modified: null }],
  },
  { id: "trash", path: "/Users/me/.Trash", bytes: null, cleanable: false, partial: false, top: [] },
];

describe("StoragePage", () => {
  it("scans, asks before moving an item to the Trash, and never offers it for the Trash area", async () => {
    mocks.storageScan.mockResolvedValue(areas);
    mocks.storageTrash.mockResolvedValue(null);
    render(
      <I18nProvider>
        <StoragePage />
      </I18nProvider>,
    );
    fireEvent.click(screen.getByRole("button", { name: uz.disk.scan }));
    expect(await screen.findByText("big.dmg")).toBeTruthy();
    expect(screen.getByText(uz.disk.unknown)).toBeTruthy();
    // Only one item is cleanable, so only one Trash button.
    const buttons = screen.getAllByRole("button", { name: uz.disk.trash });
    expect(buttons).toHaveLength(1);
    fireEvent.click(buttons[0]!);
    expect(mocks.storageTrash).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: uz.disk.confirm }));
    expect(mocks.storageTrash).toHaveBeenCalledWith("/Users/me/Downloads/big.dmg");
    await waitFor(() => expect(screen.queryByText("big.dmg")).toBeNull());
    expect(screen.getByRole("status").textContent).toContain("big.dmg");
  });

  it("explains a refused move", async () => {
    mocks.storageScan.mockResolvedValue(areas);
    mocks.storageTrash.mockRejectedValue({ code: "trash_failed", message: "in use" });
    render(
      <I18nProvider>
        <StoragePage />
      </I18nProvider>,
    );
    fireEvent.click(screen.getByRole("button", { name: uz.disk.scan }));
    fireEvent.click(await screen.findByRole("button", { name: uz.disk.trash }));
    fireEvent.click(screen.getByRole("button", { name: uz.disk.confirm }));
    expect((await screen.findByRole("alert")).textContent).toBe(uz.errors.trash_failed);
    expect(screen.getByText("big.dmg")).toBeTruthy();
  });
});
