import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ providersList: vi.fn() }));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));

import { I18nProvider, uz } from "../i18n";
import { SetupCard } from "./SetupCard";

afterEach(cleanup);

const show = () =>
  render(
    <I18nProvider>
      <SetupCard />
    </I18nProvider>,
  );

it("follows the steps: Ollama first, then only the model; a check without a model says so", async () => {
  mocks.providersList.mockResolvedValue([{ id: "ollama", usable: false, reachable: false }]);
  show();
  expect(await screen.findByText(uz.home.setup.localInstall)).toBeTruthy();
  expect(screen.getByText("https://ollama.com/download")).toBeTruthy();
  expect(screen.getByRole("link", { name: uz.home.setup.cloudAction }).getAttribute("href")).toBe("#/settings/models");
  mocks.providersList.mockResolvedValue([{ id: "ollama", usable: false, reachable: true }]);
  fireEvent.click(screen.getByRole("button", { name: uz.home.setup.recheck }));
  expect(await screen.findByText(uz.home.setup.localRunning)).toBeTruthy();
  expect(screen.queryByText(uz.home.setup.localInstall)).toBeNull();
  expect(await screen.findByText(uz.home.setup.stillNone)).toBeTruthy();
});
