import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  documentPick: vi.fn(),
  documentOpen: vi.fn(),
  documentsReveal: vi.fn(),
}));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));
vi.mock("../components/CapabilityPanel", () => ({ CapabilityPanel: () => null }));

import { takeAskDraft } from "../ask/handoff";
import { createI18n, I18nProvider, uz } from "../i18n";
import { DocumentsPage } from "./DocumentsPage";

afterEach(cleanup);
beforeEach(() => {
  vi.resetAllMocks();
  takeAskDraft();
  window.location.hash = "#/documents";
});

const { t, formatNumber } = createI18n("uz");
const pdf = {
  path: "/Users/me/Documents/shartnoma.pdf",
  name: "shartnoma.pdf",
  kind: "pdf",
  pages: 12,
  chars: 64_000,
  truncated: true,
  text: "Shartnoma №7\n\n1. Tomonlar",
};

function renderPage() {
  render(
    <I18nProvider>
      <DocumentsPage />
    </I18nProvider>,
  );
}

describe("DocumentsPage", () => {
  it("opens a document, shows its text and hands a summary request to Ask without sending it", async () => {
    mocks.documentPick.mockResolvedValue(pdf);
    renderPage();
    fireEvent.click(screen.getByRole("button", { name: uz.documents.pick }));
    expect(mocks.documentPick).toHaveBeenCalledWith(uz.documents.pickMessage);
    const text = await screen.findByLabelText(uz.documents.textLabel);
    expect(text.textContent).toBe(pdf.text);
    // Number formatting uses a narrow no-break space; compare with spaces normalized.
    const norm = (s: string) => s.replace(/\s+/g, " ");
    const summary = norm(
      t("documents.summaryPages", { kind: uz.documents.kind.pdf, pages: formatNumber(12), chars: formatNumber(64_000) }),
    );
    expect(screen.getByText((_, el) => el?.tagName === "P" && norm(el.textContent ?? "") === summary)).toBeTruthy();
    expect(screen.getByText(uz.documents.truncated)).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: uz.documents.ask }));
    expect(window.location.hash).toBe("#/ask");
    expect(takeAskDraft()).toBe(t("documents.askText", { name: pdf.name, path: pdf.path }));
    expect(takeAskDraft()).toBeNull();
  });

  it("says so when a document has no text and explains refusals", async () => {
    mocks.documentPick.mockResolvedValueOnce({ ...pdf, text: "", chars: 0, truncated: false });
    renderPage();
    fireEvent.click(screen.getByRole("button", { name: uz.documents.pick }));
    expect(await screen.findByText(uz.documents.empty)).toBeTruthy();

    mocks.documentPick.mockRejectedValueOnce(Object.assign(new Error("no"), { code: "pdftotext_missing" }));
    fireEvent.click(screen.getByRole("button", { name: uz.documents.pickOther }));
    expect((await screen.findByRole("alert")).textContent).toBe(uz.errors.pdftotext_missing);
  });

  it("names sheets and slides for spreadsheets and decks", async () => {
    mocks.documentPick.mockResolvedValueOnce({ ...pdf, name: "b.xlsx", kind: "sheet", pages: 3, truncated: false });
    renderPage();
    fireEvent.click(screen.getByRole("button", { name: uz.documents.pick }));
    const norm = (s: string) => s.replace(/\s+/g, " ");
    const sheets = norm(
      t("documents.summarySheets", { kind: uz.documents.kind.sheet, pages: formatNumber(3), chars: formatNumber(64_000) }),
    );
    expect(await screen.findByText((_, el) => el?.tagName === "P" && norm(el.textContent ?? "") === sheets)).toBeTruthy();

    mocks.documentPick.mockResolvedValueOnce({ ...pdf, name: "d.pptx", kind: "slides", pages: 9, truncated: false });
    fireEvent.click(screen.getByRole("button", { name: uz.documents.pickOther }));
    const slides = norm(
      t("documents.summarySlides", { kind: uz.documents.kind.slides, pages: formatNumber(9), chars: formatNumber(64_000) }),
    );
    expect(await screen.findByText((_, el) => el?.tagName === "P" && norm(el.textContent ?? "") === slides)).toBeTruthy();
  });

  it("opens the created documents folder or says none exist yet", async () => {
    mocks.documentsReveal.mockRejectedValueOnce({ code: "documents_none", message: "x" });
    renderPage();
    expect(screen.getByText(uz.documents.createHint)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: uz.documents.created }));
    expect(mocks.documentsReveal).toHaveBeenCalledOnce();
    expect((await screen.findByRole("alert")).textContent).toBe(uz.errors.documents_none);
  });

  it("a cancelled panel changes nothing", async () => {
    mocks.documentPick.mockResolvedValue(null);
    renderPage();
    fireEvent.click(screen.getByRole("button", { name: uz.documents.pick }));
    expect(await screen.findByRole("button", { name: uz.documents.pick })).toBeTruthy();
    expect(screen.queryByLabelText(uz.documents.textLabel)).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
