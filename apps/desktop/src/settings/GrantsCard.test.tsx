import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { GrantView } from "@hamza/ipc-types";
import { I18nProvider } from "../i18n";
import { GrantRow } from "./GrantsCard";

afterEach(cleanup);

const grant: GrantView = {
  id: 7,
  capability: "notes.create",
  scopeKind: "path_tree",
  scopeValue: "/Users/me/HAMZA/notes",
  maxRisk: "MODIFYING",
  origin: "user_approval",
  createdAt: 1_765_000_000,
  expiresAt: null,
};

describe("GrantRow", () => {
  it("shows the localized capability, scope and risk, and revokes on click", () => {
    const onRevoke = vi.fn();
    render(
      <I18nProvider>
        <ul>
          <GrantRow grant={grant} onRevoke={onRevoke} />
        </ul>
      </I18nProvider>,
    );
    expect(screen.getByText("Eslatma yaratish")).toBeTruthy();
    expect(screen.getByText(/Faqat: \/Users\/me\/HAMZA\/notes/)).toBeTruthy();
    expect(screen.getByText(/Maʼlumotni oʻzgartiradi/)).toBeTruthy();
    expect(screen.getByText(/muddatsiz/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Bekor qilish" }));
    expect(onRevoke).toHaveBeenCalledOnce();
  });
});
