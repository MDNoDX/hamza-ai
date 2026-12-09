import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  shellOptions: vi.fn(),
  shellSetBackground: vi.fn(),
  shellSetLaunchAtLogin: vi.fn(),
}));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));

import { I18nProvider, uz } from "../i18n";
import { BackgroundCard } from "./BackgroundCard";

afterEach(cleanup);

describe("BackgroundCard", () => {
  it("shows the core's state and explains a refused login item", async () => {
    mocks.shellOptions.mockResolvedValue({ background: true, launchAtLogin: false });
    mocks.shellSetBackground.mockResolvedValue({ background: false, launchAtLogin: false });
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
});
