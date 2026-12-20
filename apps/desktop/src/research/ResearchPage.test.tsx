import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  webOpen: vi.fn(),
  webSearch: vi.fn(),
  webSearchStatus: vi.fn(),
  webSearchSetKey: vi.fn(),
  webSearchRemoveKey: vi.fn(),
  webSearchOpenKeyPage: vi.fn(),
}));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));
vi.mock("../components/CapabilityPanel", () => ({ CapabilityPanel: () => null }));

import { takeAskDraft } from "../ask/handoff";
import { createI18n, I18nProvider, uz } from "../i18n";
import { ResearchPage } from "./ResearchPage";

afterEach(cleanup);
const noKey = { keySaved: false, used: 0, limit: 900, month: "2026-12" };
beforeEach(() => {
  vi.resetAllMocks();
  mocks.webSearchStatus.mockResolvedValue(noKey);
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

  it("saves a Brave key, searches, reads a result in place and hands the search to Ask", async () => {
    mocks.webSearchSetKey.mockResolvedValue({ ...noKey, keySaved: true });
    mocks.webSearch.mockResolvedValue({
      query: "Toshkent metro",
      hits: [{ title: "Metro", url: "https://kun.uz/metro", snippet: "Yangi bekat.", age: "1 kun" }],
      used: 1,
      limit: 900,
    });
    mocks.webOpen.mockResolvedValue(page);
    renderPage();
    expect(await screen.findByText(uz.research.searchNote)).toBeTruthy();
    expect(screen.queryByLabelText(uz.research.searchLabel)).toBeNull();
    const keyField = screen.getByLabelText(uz.searchKey.keyLabel) as HTMLInputElement;
    fireEvent.change(keyField, { target: { value: "BSA-key-123456789" } });
    fireEvent.click(screen.getByRole("button", { name: uz.providers.saveKey }));
    expect(mocks.webSearchSetKey).toHaveBeenCalledWith("BSA-key-123456789");

    const search = await screen.findByLabelText(uz.research.searchLabel);
    // The key is not kept on the page.
    expect(screen.queryByDisplayValue("BSA-key-123456789")).toBeNull();
    fireEvent.change(search, { target: { value: "Toshkent metro" } });
    fireEvent.click(screen.getByRole("button", { name: uz.research.search }));
    expect(mocks.webSearch).toHaveBeenCalledWith("Toshkent metro");
    expect(await screen.findByText("Yangi bekat.")).toBeTruthy();
    expect(screen.getAllByText(t("searchKey.usage", { used: "1", limit: "900" })).length).toBeGreaterThan(0);

    fireEvent.click(screen.getByRole("button", { name: t("research.openLink", { url: "https://kun.uz/metro" }) }));
    expect(mocks.webOpen).toHaveBeenCalledWith("https://kun.uz/metro");
    await screen.findByLabelText(uz.research.textLabel);

    const [askButton] = screen.getAllByRole("button", { name: uz.research.ask });
    if (!askButton) throw new Error("no ask button");
    fireEvent.click(askButton);
    expect(takeAskDraft()).toBe(t("research.askSearchText", { query: "Toshkent metro" }));
  });

  it("explains a refused address", async () => {
    mocks.webOpen.mockRejectedValue({ code: "web_private", message: "x" });
    renderPage();
    fireEvent.change(screen.getByLabelText(uz.research.urlLabel), { target: { value: "http://localhost" } });
    fireEvent.click(screen.getByRole("button", { name: uz.research.open }));
    expect((await screen.findByRole("alert")).textContent).toBe(uz.errors.web_private);
  });
});
