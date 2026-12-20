import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ webOpen: vi.fn() }));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));
vi.mock("../components/CapabilityPanel", () => ({ CapabilityPanel: () => null }));

import { takeAskDraft } from "../ask/handoff";
import { createI18n, I18nProvider, uz } from "../i18n";
import { ResearchPage } from "./ResearchPage";

afterEach(cleanup);
beforeEach(() => {
  vi.resetAllMocks();
  takeAskDraft();
  window.location.hash = "#/research";
});

const { t } = createI18n("uz");
const page = {
  url: "https://kun.uz/news/1",
  finalUrl: "https://kun.uz/news/1-yangilik",
  title: "Yangilik",
  kind: "html",
  chars: 120,
  truncated: false,
  text: "Bugun Toshkentda havo ochiq.",
  links: [{ text: "Arxiv", url: "https://kun.uz/arxiv" }],
};

function renderPage() {
  render(
    <I18nProvider>
      <ResearchPage />
    </I18nProvider>,
  );
}

describe("ResearchPage", () => {
  it("reads a page, shows text and links, reads a link in place and hands a cited summary to Ask", async () => {
    mocks.webOpen.mockResolvedValue(page);
    renderPage();
    const field = screen.getByLabelText(uz.research.urlLabel);
    fireEvent.change(field, { target: { value: " https://kun.uz/news/1 " } });
    fireEvent.click(screen.getByRole("button", { name: uz.research.open }));
    expect(mocks.webOpen).toHaveBeenCalledWith("https://kun.uz/news/1");
    expect((await screen.findByLabelText(uz.research.textLabel)).textContent).toBe(page.text);
    expect(screen.getByText(t("research.redirected", { url: page.finalUrl }))).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: t("research.openLink", { url: "https://kun.uz/arxiv" }) }));
    expect(mocks.webOpen).toHaveBeenLastCalledWith("https://kun.uz/arxiv");
    await screen.findByLabelText(uz.research.textLabel);

    fireEvent.click(screen.getByRole("button", { name: uz.research.ask }));
    expect(window.location.hash).toBe("#/ask");
    expect(takeAskDraft()).toBe(t("research.askText", { url: page.finalUrl }));
  });

  it("explains a refused address", async () => {
    mocks.webOpen.mockRejectedValue({ code: "web_private", message: "x" });
    renderPage();
    fireEvent.change(screen.getByLabelText(uz.research.urlLabel), { target: { value: "http://localhost" } });
    fireEvent.click(screen.getByRole("button", { name: uz.research.open }));
    expect((await screen.findByRole("alert")).textContent).toBe(uz.errors.web_private);
  });
});
