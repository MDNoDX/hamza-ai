import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { I18nProvider, uz } from "../i18n";
import { LicensesCard } from "./LicensesCard";

afterEach(cleanup);

it("shows the third-party notices on request, bundled model included, and hides them again", async () => {
  render(
    <I18nProvider>
      <LicensesCard />
    </I18nProvider>,
  );
  expect(screen.queryByRole("region", { name: uz.settings.licenses.text })).toBeNull();
  fireEvent.click(screen.getByText(uz.settings.licenses.show));
  const box = await screen.findByRole("region", { name: uz.settings.licenses.text }, { timeout: 5000 });
  for (const part of ["HAMZA: third-party notices", "- Silero VAD", "- tauri ", "- react ", "Mozilla Public License"]) {
    expect(box.textContent).toContain(part);
  }
  fireEvent.click(screen.getByText(uz.settings.licenses.hide));
  expect(screen.queryByRole("region", { name: uz.settings.licenses.text })).toBeNull();
});
