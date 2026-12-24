import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { SkillView } from "@hamza/ipc-types";

const ipc = vi.hoisted(() => ({
  skillsList: vi.fn(),
  skillSetEnabled: vi.fn(),
  skillSave: vi.fn(),
  skillImport: vi.fn(),
  skillDelete: vi.fn(),
}));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc }));

import { takeAskDraft } from "../ask/handoff";
import { I18nProvider, uz } from "../i18n";
import { commandName, SkillsPage } from "./SkillsPage";

const skill = (over: Partial<SkillView>): SkillView => ({
  name: "tarjimon",
  title: "Tarjimon",
  titleEn: "Translator",
  description: "Tarjima qiladi",
  descriptionEn: null,
  triggers: ["tarjima"],
  body: "Work as a translator.",
  hash: "h1",
  builtin: true,
  state: "on",
  errorCode: null,
  ...over,
});
const OWN = skill({ name: "begona", title: "Begona", builtin: false, state: "needs_review", body: "Begona matn", hash: "h2" });

const page = () =>
  render(
    <I18nProvider>
      <SkillsPage />
    </I18nProvider>,
  );

beforeEach(() => ipc.skillsList.mockResolvedValue([OWN, skill({})]));
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("SkillsPage", () => {
  it("an imported skill can be turned on only from under its full text, with the hash that was shown", async () => {
    ipc.skillSetEnabled.mockResolvedValue([{ ...OWN, state: "on" }]);
    page();
    const row = (await screen.findByText("Begona")).closest("li") as HTMLElement;
    expect(within(row).getByText(uz.skills.needsReview)).toBeTruthy();
    expect(within(row).queryByRole("checkbox")).toBeNull();
    expect(within(row).queryByRole("button", { name: uz.skills.review })).toBeNull();
    fireEvent.click(within(row).getByRole("button", { name: uz.skills.show }));
    expect(within(row).getByText("Begona matn")).toBeTruthy();
    fireEvent.click(within(row).getByRole("button", { name: uz.skills.review }));
    expect(ipc.skillSetEnabled).toHaveBeenCalledWith("begona", true, "h2");
    expect(await within(row).findByRole("checkbox")).toHaveProperty("checked", true);
  });

  it("a built-in skill can be turned off and used, not edited or removed", async () => {
    ipc.skillSetEnabled.mockRejectedValue(Object.assign(new Error("x"), { code: "skill_changed" }));
    page();
    const row = (await screen.findByText("Tarjimon")).closest("li") as HTMLElement;
    expect(within(row).queryByRole("button", { name: uz.skills.edit })).toBeNull();
    expect(within(row).queryByRole("button", { name: uz.skills.remove })).toBeNull();
    fireEvent.click(within(row).getByRole("checkbox"));
    expect(ipc.skillSetEnabled).toHaveBeenCalledWith("tarjimon", false, "h1");
    expect((await screen.findByRole("alert")).textContent).toBe(uz.errors.skill_changed);
    fireEvent.click(within(row).getByRole("button", { name: uz.skills.use }));
    expect(takeAskDraft()).toBe("/tarjimon ");
    expect(window.location.hash).toBe("#/ask");
  });

  it("writes a new skill; removing one asks first", async () => {
    ipc.skillSave.mockResolvedValue([OWN]);
    ipc.skillDelete.mockResolvedValue([]);
    page();
    fireEvent.click(await screen.findByRole("button", { name: uz.skills.create }));
    const type = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });
    type(uz.skills.form.title, "Toʻy taklifnomasi");
    type(uz.skills.form.description, "Taklifnoma yozadi");
    type(uz.skills.form.triggers, "taklifnoma, toʻyga");
    type(uz.skills.form.body, "Samimiy yoz.");
    fireEvent.click(screen.getByRole("button", { name: uz.skills.save }));
    expect(ipc.skillSave).toHaveBeenCalledWith({
      title: "Toʻy taklifnomasi",
      name: "toy-taklifnomasi",
      description: "Taklifnoma yozadi",
      triggers: ["taklifnoma", " toʻyga"],
      body: "Samimiy yoz.",
      replace: false,
    });
    await waitFor(() => expect(screen.queryByRole("button", { name: uz.skills.save })).toBeNull());
    fireEvent.click(screen.getByRole("button", { name: uz.skills.remove }));
    expect(ipc.skillDelete).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: uz.skills.confirmRemove }));
    await waitFor(() => expect(ipc.skillDelete).toHaveBeenCalledWith("begona"));
  });

  it("makes a command from a title", () => {
    expect(commandName("  Gʻalaba & Sovgʻa! ")).toBe("galaba-sovga");
  });
});
