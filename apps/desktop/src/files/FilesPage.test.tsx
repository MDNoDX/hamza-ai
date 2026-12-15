import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  filesPick: vi.fn(),
  filesScan: vi.fn(),
  filesTrashDuplicate: vi.fn(),
}));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));
vi.mock("../components/CapabilityPanel", () => ({ CapabilityPanel: () => null }));

import { I18nProvider, uz } from "../i18n";
import { FilesPage } from "./FilesPage";

afterEach(cleanup);
beforeEach(() => vi.resetAllMocks());

const root = "/Users/me/Documents";
const report = {
  root,
  files: 120,
  bytes: 5_000_000_000,
  partial: false,
  largest: [
    { path: `${root}/video/talk.mov`, bytes: 2_000_000_000, modified: 1_765_000_000 },
    { path: `${root}/old/copy.pdf`, bytes: 30_000_000, modified: 1_760_000_000 },
  ],
  duplicates: [
    {
      hash: "ab".repeat(32),
      bytes: 30_000_000,
      files: [
        { path: `${root}/report.pdf`, bytes: 30_000_000, modified: 1_700_000_000 },
        { path: `${root}/old/copy.pdf`, bytes: 30_000_000, modified: 1_760_000_000 },
      ],
    },
  ],
};

function renderPage() {
  render(
    <I18nProvider>
      <FilesPage />
    </I18nProvider>,
  );
}

describe("FilesPage", () => {
  it("picks a folder, lists the biggest files and moves a duplicate only after confirming", async () => {
    mocks.filesPick.mockResolvedValue(report);
    mocks.filesTrashDuplicate.mockResolvedValue(null);
    renderPage();
    fireEvent.click(screen.getByRole("button", { name: uz.files.pick }));
    expect(mocks.filesPick).toHaveBeenCalledWith(uz.files.pickMessage);
    expect(await screen.findByText("talk.mov")).toBeTruthy();
    const group = screen.getByRole("group");
    // The oldest copy stays by default; only the other one can go to the Trash.
    expect(within(group).getAllByRole("button", { name: uz.files.trash })).toHaveLength(1);
    fireEvent.click(within(group).getByRole("button", { name: uz.files.trash }));
    expect(mocks.filesTrashDuplicate).not.toHaveBeenCalled();
    fireEvent.click(within(group).getByRole("button", { name: uz.files.confirm }));
    expect(mocks.filesTrashDuplicate).toHaveBeenCalledWith(
      `${root}/old/copy.pdf`,
      `${root}/report.pdf`,
      "ab".repeat(32),
    );
    // The group is gone (one copy left) and the moved file left the biggest list too.
    await waitFor(() => expect(screen.queryByRole("group")).toBeNull());
    expect(screen.queryByText("copy.pdf")).toBeNull();
    expect(screen.getByText(uz.files.duplicatesNone)).toBeTruthy();
    expect(screen.getByRole("status").textContent).toContain("copy.pdf");
  });

  it("keeps the copy the owner chooses", async () => {
    mocks.filesPick.mockResolvedValue(report);
    mocks.filesTrashDuplicate.mockResolvedValue(null);
    renderPage();
    fireEvent.click(screen.getByRole("button", { name: uz.files.pick }));
    const group = await screen.findByRole("group");
    const radios = within(group).getAllByRole("radio");
    fireEvent.click(radios[1]!);
    fireEvent.click(within(group).getByRole("button", { name: uz.files.trash }));
    fireEvent.click(within(group).getByRole("button", { name: uz.files.confirm }));
    expect(mocks.filesTrashDuplicate).toHaveBeenCalledWith(
      `${root}/report.pdf`,
      `${root}/old/copy.pdf`,
      "ab".repeat(32),
    );
  });

  it("explains a refused move, keeps the list and rescans the same folder", async () => {
    mocks.filesPick.mockResolvedValue(report);
    mocks.filesScan.mockResolvedValue({ ...report, duplicates: [] });
    mocks.filesTrashDuplicate.mockRejectedValue({ code: "dedupe_refused", message: "changed" });
    renderPage();
    fireEvent.click(screen.getByRole("button", { name: uz.files.pick }));
    const group = await screen.findByRole("group");
    fireEvent.click(within(group).getByRole("button", { name: uz.files.trash }));
    fireEvent.click(within(group).getByRole("button", { name: uz.files.confirm }));
    expect((await screen.findByRole("alert")).textContent).toBe(uz.errors.dedupe_refused);
    expect(screen.getByRole("group")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: uz.files.rescan }));
    expect(mocks.filesScan).toHaveBeenCalledWith(root);
    expect(await screen.findByText(uz.files.duplicatesNone)).toBeTruthy();
  });

  it("a cancelled folder panel changes nothing", async () => {
    mocks.filesPick.mockResolvedValue(null);
    renderPage();
    fireEvent.click(screen.getByRole("button", { name: uz.files.pick }));
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    expect(screen.queryByText(uz.files.largest)).toBeNull();
    expect(screen.getByRole("button", { name: uz.files.pick })).toBeTruthy();
  });
});
