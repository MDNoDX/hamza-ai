import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MemoryOverviewView, MemoryView } from "@hamza/ipc-types";

const mocks = vi.hoisted(() => ({
  memoryOverview: vi.fn(),
  memorySave: vi.fn(),
  memoryDelete: vi.fn(),
  memorySetOptions: vi.fn(),
  memoryExport: vi.fn(),
}));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));

import { I18nProvider, uz } from "../i18n";
import { MemoryCard } from "./MemoryCard";

const mine: MemoryView = {
  id: 1,
  kind: "preference",
  text: "Javoblar qisqa boʻlsin",
  approved: true,
  fromAssistant: false,
  createdAt: 1_765_000_000,
  updatedAt: 1_765_000_000,
};
const hamzas: MemoryView = { ...mine, id: 2, kind: "project", text: "HAMZA Tauri 2 da", fromAssistant: true };
const overview = (items: MemoryView[], enabled = true, cloud = false): MemoryOverviewView => ({ enabled, cloud, items });

beforeEach(() => {
  Object.values(mocks).forEach((m) => m.mockReset());
});
afterEach(cleanup);

const renderCard = () =>
  render(
    <I18nProvider>
      <MemoryCard />
    </I18nProvider>,
  );

describe("MemoryCard", () => {
  it("lists memories with who wrote them, adds one and shows the core's refusal of secrets", async () => {
    mocks.memoryOverview.mockResolvedValue(overview([hamzas, mine]));
    mocks.memorySave.mockResolvedValueOnce({ ...mine, id: 3, text: "Kod izohlari inglizcha" });
    renderCard();
    expect(await screen.findByText(mine.text)).toBeTruthy();
    expect(screen.getByText(new RegExp(uz.memory.byHamza))).toBeTruthy();
    expect(screen.getByText(new RegExp(uz.memory.byYou))).toBeTruthy();
    expect((screen.getByLabelText(new RegExp(uz.memory.cloud)) as HTMLInputElement).checked).toBe(false);
    expect(screen.getByText(uz.memory.cloudOffNote)).toBeTruthy();

    const [text] = screen.getAllByLabelText(uz.memory.textLabel) as HTMLInputElement[];
    fireEvent.change(text!, { target: { value: "Kod izohlari inglizcha" } });
    fireEvent.click(screen.getByRole("button", { name: uz.memory.add }));
    await waitFor(() =>
      expect(mocks.memorySave).toHaveBeenCalledWith({ id: null, kind: "preference", text: "Kod izohlari inglizcha" }),
    );
    await waitFor(() => expect(text!.value).toBe(""));

    mocks.memorySave.mockRejectedValueOnce({ code: "memory_sensitive", message: "secret" });
    fireEvent.change(text!, { target: { value: "parolim 1234" } });
    fireEvent.click(screen.getByRole("button", { name: uz.memory.add }));
    expect(await screen.findByText(uz.errors.memory_sensitive)).toBeTruthy();
  });

  it("deletes only after a second click, searches, exports and switches cloud sharing", async () => {
    mocks.memoryOverview.mockResolvedValue(overview([mine]));
    mocks.memoryDelete.mockResolvedValue(null);
    mocks.memoryExport.mockResolvedValue("/Users/x/Downloads/HAMZA-xotira-1.json");
    mocks.memorySetOptions.mockResolvedValue(overview([mine], true, true));
    renderCard();
    await screen.findByText(mine.text);

    fireEvent.click(screen.getByRole("button", { name: uz.memory.delete }));
    expect(mocks.memoryDelete).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: uz.memory.confirmDelete }));
    await waitFor(() => expect(mocks.memoryDelete).toHaveBeenCalledWith(1));

    fireEvent.change(screen.getByPlaceholderText(uz.memory.search), { target: { value: "qisqa" } });
    await waitFor(() => expect(mocks.memoryOverview).toHaveBeenLastCalledWith("qisqa"));

    fireEvent.click(screen.getByRole("button", { name: uz.memory.export }));
    expect(await screen.findByText(/HAMZA-xotira-1\.json/)).toBeTruthy();

    fireEvent.click(screen.getByLabelText(new RegExp(uz.memory.cloud)));
    expect(mocks.memorySetOptions).toHaveBeenCalledWith(true, true);
  });

  it("shows an empty state and disables cloud sharing while memory is off", async () => {
    mocks.memoryOverview.mockResolvedValue(overview([], false, false));
    renderCard();
    expect(await screen.findByText(uz.memory.emptyTitle)).toBeTruthy();
    expect((screen.getByLabelText(new RegExp(uz.memory.cloud)) as HTMLInputElement).disabled).toBe(true);
    expect(screen.queryByRole("button", { name: uz.memory.export })).toBeNull();
  });
});
