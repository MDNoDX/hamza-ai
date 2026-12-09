import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ providerOpenKeyPage: vi.fn() }));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));

import { I18nProvider, uz } from "../i18n";
import { KEY_NOTICES, NewKeyButton } from "./NewKeyButton";

afterEach(cleanup);

describe("NewKeyButton", () => {
  it("is offered for key failures only", () => {
    expect(KEY_NOTICES.has("provider_key_failed")).toBe(true);
    expect(KEY_NOTICES.has("provider_no_credit")).toBe(true);
    expect(KEY_NOTICES.has("budget_exceeded")).toBe(false);
  });

  it("opens the provider's key page and says so when it cannot", async () => {
    mocks.providerOpenKeyPage.mockRejectedValueOnce(new Error("no"));
    render(
      <I18nProvider>
        <NewKeyButton provider="gemini" />
      </I18nProvider>,
    );
    fireEvent.click(screen.getByRole("button", { name: uz.ask.newKey }));
    expect(mocks.providerOpenKeyPage).toHaveBeenCalledWith("gemini");
    await waitFor(() => expect(screen.getByText(uz.ask.newKeyFailed, { exact: false })).toBeTruthy());
  });
});
