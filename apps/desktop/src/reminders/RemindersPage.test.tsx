import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ReminderFiredView, ReminderView } from "@hamza/ipc-types";

const mocks = vi.hoisted(() => ({
  remindersList: vi.fn(),
  reminderCreate: vi.fn(),
  reminderSetEnabled: vi.fn(),
  reminderDelete: vi.fn(),
  remindersWatch: vi.fn(),
}));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));
vi.mock("../components/CapabilityPanel", () => ({ CapabilityPanel: () => null }));

import { I18nProvider, uz } from "../i18n";
import { ReminderAlerts } from "./ReminderAlerts";
import { localInputValue, RemindersPage } from "./RemindersPage";

afterEach(cleanup);
beforeEach(() => vi.resetAllMocks());

const daily: ReminderView = {
  id: 1,
  title: "Dori ichish",
  repeat: "daily",
  firstAt: 1_800_000_000,
  nextAt: 1_800_086_400,
  enabled: true,
  fromAssistant: true,
  lastFiredAt: null,
};

function renderPage() {
  render(
    <I18nProvider>
      <RemindersPage />
    </I18nProvider>,
  );
}

describe("RemindersPage", () => {
  it("adds a reminder at the chosen local time and lists what the core returns", async () => {
    mocks.remindersList.mockResolvedValueOnce([]).mockResolvedValue([daily]);
    mocks.reminderCreate.mockResolvedValue(daily);
    renderPage();
    expect(await screen.findByText(uz.reminders.empty)).toBeTruthy();

    fireEvent.change(screen.getByLabelText(uz.reminders.titleLabel), { target: { value: "Dori ichish" } });
    const at = new Date(2027, 0, 5, 9, 30);
    fireEvent.change(screen.getByLabelText(uz.reminders.atLabel), { target: { value: localInputValue(at) } });
    fireEvent.change(screen.getByLabelText(uz.reminders.repeatLabel), { target: { value: "daily" } });
    fireEvent.click(screen.getByRole("button", { name: uz.reminders.add }));
    expect(mocks.reminderCreate).toHaveBeenCalledWith({
      title: "Dori ichish",
      at: Math.floor(at.getTime() / 1000),
      repeat: "daily",
    });
    expect(await screen.findByText("Dori ichish")).toBeTruthy();
    expect(screen.getByText(new RegExp(uz.reminders.byHamza))).toBeTruthy();
  });

  it("pauses, and deletes only after a second confirming click", async () => {
    mocks.remindersList.mockResolvedValue([daily]);
    mocks.reminderSetEnabled.mockResolvedValue({ ...daily, enabled: false });
    mocks.reminderDelete.mockResolvedValue(null);
    renderPage();
    fireEvent.click(await screen.findByRole("button", { name: uz.reminders.pause }));
    expect(mocks.reminderSetEnabled).toHaveBeenCalledWith(1, false);
    await waitFor(() => expect(mocks.remindersList).toHaveBeenCalledTimes(2));

    fireEvent.click(screen.getByRole("button", { name: `«Dori ichish» eslatmasini oʻchirish` }));
    expect(mocks.reminderDelete).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: uz.reminders.confirmDelete }));
    await waitFor(() => expect(mocks.reminderDelete).toHaveBeenCalledWith(1));
  });

  it("shows the core's error code in Uzbek", async () => {
    mocks.remindersList.mockResolvedValue([]);
    mocks.reminderCreate.mockRejectedValue({ code: "reminder_past", message: "past" });
    renderPage();
    fireEvent.change(screen.getByLabelText(uz.reminders.titleLabel), { target: { value: "x" } });
    fireEvent.click(screen.getByRole("button", { name: uz.reminders.add }));
    expect((await screen.findByRole("alert")).textContent).toBe(uz.errors.reminder_past);
  });
});

describe("ReminderAlerts", () => {
  it("shows a fired reminder until dismissed and explains when notifications are off", async () => {
    let fire: (e: ReminderFiredView) => void = () => undefined;
    mocks.remindersWatch.mockImplementation((cb: (e: ReminderFiredView) => void) => {
      fire = cb;
      return Promise.resolve(null);
    });
    render(
      <I18nProvider>
        <ReminderAlerts />
      </I18nProvider>,
    );
    expect(screen.queryByRole("alert")).toBeNull();
    act(() => fire({ id: 1, title: "Dori ichish", firedAt: 1_800_000_000, notified: "denied" }));
    const alert = screen.getByRole("alert");
    expect(alert.textContent).toContain("Dori ichish");
    expect(alert.textContent).toContain(uz.reminders.notificationsOff);
    fireEvent.click(screen.getByRole("button", { name: uz.reminders.dismiss }));
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
