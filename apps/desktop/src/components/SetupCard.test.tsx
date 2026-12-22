import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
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

it("guides a new owner until a chat model is usable, then goes away", async () => {
  mocks.providersList.mockResolvedValueOnce([
    { id: "ollama", usable: false, reachable: false },
    { id: "ai-voice", usable: true, reachable: true },
  ]);
  show();
  expect(await screen.findByText(uz.home.setup.localInstall)).toBeTruthy();
  mocks.providersList.mockResolvedValueOnce([{ id: "ollama", usable: false, reachable: true }]);
  fireEvent.click(screen.getByRole("button", { name: uz.home.setup.recheck }));
  expect(await screen.findByText(uz.home.setup.localRunning)).toBeTruthy();
  mocks.providersList.mockResolvedValueOnce([{ id: "ollama", usable: true, reachable: true }]);
  fireEvent.click(screen.getByRole("button", { name: uz.home.setup.recheck }));
  await waitFor(() => expect(screen.queryByText(uz.home.setup.title)).toBeNull());
});
