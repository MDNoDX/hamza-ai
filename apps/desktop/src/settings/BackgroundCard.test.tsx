import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  shellOptions: vi.fn(),
  shellSetBackground: vi.fn(),
  shellSetLaunchAtLogin: vi.fn(),
  shellSetSummon: vi.fn(),
}));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));

import { I18nProvider, uz } from "../i18n";
import { BackgroundCard } from "./BackgroundCard";

afterEach(cleanup);

describe("BackgroundCard", () => {
  it("shows the core's state and explains a refused login item", async () => {
    mocks.shellOptions.mockResolvedValue({ background: true, launchAtLogin: false, summon: "alt_space" });
    mocks.shellSetBackground.mockResolvedValue({ background: false, launchAtLogin: false, summon: "alt_space" });
    mocks.shellSetLaunchAtLogin.mockRejectedValue({ code: "not_bundled", message: "dev build" });
    render(
      <I18nProvider>
        <BackgroundCard />
      </I18nProvider>,
    );
    const bg = (await screen.findByLabelText(uz.shell.background)) as HTMLInputElement;
    expect(bg.checked).toBe(true);
    fireEvent.click(bg);
    expect(mocks.shellSetBackground).toHaveBeenCalledWith(false);
    await waitFor(() => expect((screen.getByLabelText(uz.shell.background) as HTMLInputElement).checked).toBe(false));
    fireEvent.click(screen.getByLabelText(uz.shell.login));
    expect(mocks.shellSetLaunchAtLogin).toHaveBeenCalledWith(true);
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.getByRole("alert").textContent).toBe(uz.errors.not_bundled);
  });

  it("says when the chosen call key does not work, until another one is picked", async () => {
    const view = { background: true, launchAtLogin: false, summon: "alt_space", summonFailed: true };
    mocks.shellOptions.mockResolvedValue(view);
    mocks.shellSetSummon.mockResolvedValueOnce({ ...view, summon: "ctrl_alt_space", summonFailed: false });
    render(
      <I18nProvider>
        <BackgroundCard />
      </I18nProvider>,
    );
    expect((await screen.findByRole("alert")).textContent).toBe(uz.shell.summonFailed);
    fireEvent.change(screen.getByLabelText(uz.shell.summon), { target: { value: "ctrl_alt_space" } });
    await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
  });

  it("changes the call key and says when another app uses it", async () => {
    mocks.shellOptions.mockResolvedValue({ background: true, launchAtLogin: false, summon: "alt_space" });
    mocks.shellSetSummon.mockRejectedValueOnce({ code: "shortcut_taken", message: "in use" });
    mocks.shellSetSummon.mockResolvedValueOnce({ background: true, launchAtLogin: false, summon: "off" });
    render(
      <I18nProvider>
        <BackgroundCard />
      </I18nProvider>,
    );
    const select = (await screen.findByLabelText(uz.shell.summon)) as HTMLSelectElement;
    fireEvent.change(select, { target: { value: "ctrl_alt_space" } });
    expect((await screen.findByRole("alert")).textContent).toBe(uz.errors.shortcut_taken);
    expect(select.value).toBe("alt_space");
    fireEvent.change(select, { target: { value: "off" } });
    await waitFor(() => expect(select.value).toBe("off"));
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
