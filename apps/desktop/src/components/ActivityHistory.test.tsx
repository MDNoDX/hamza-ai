import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ activityList: vi.fn() }));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));

import { I18nProvider, uz } from "../i18n";
import { ActivityHistory } from "./ActivityHistory";

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.useRealTimers();
});

const item = (seq: number) => ({
  seq,
  ts: 1_800_000_000 + seq,
  actor: "user",
  capability: "media.gif",
  targets: [`/Users/me/Movies/HAMZA/clip-${seq}.gif`],
  risk: "LOW",
  decision: "approved",
  outcome: "created",
});

describe("ActivityHistory", () => {
  it("filters by area and text and loads older pages", async () => {
    mocks.activityList.mockResolvedValue({ items: [item(60), item(59)], more: true });
    render(
      <I18nProvider>
        <ActivityHistory />
      </I18nProvider>,
    );
    expect(await screen.findByText("/Users/me/Movies/HAMZA/clip-60.gif")).toBeTruthy();
    expect(screen.getAllByText(uz.capabilities.media.gif.title)).toHaveLength(2);
    expect(mocks.activityList).toHaveBeenLastCalledWith(
      expect.objectContaining({ group: "all", text: null, beforeSeq: null, sinceTs: expect.any(Number) }),
    );

    fireEvent.click(screen.getByRole("button", { name: uz.history.group.studio }));
    expect(mocks.activityList).toHaveBeenLastCalledWith(expect.objectContaining({ group: "studio" }));

    vi.useFakeTimers();
    fireEvent.change(screen.getByLabelText(uz.history.search), { target: { value: " clip-59 " } });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(300);
    });
    vi.useRealTimers();
    expect(mocks.activityList).toHaveBeenLastCalledWith(expect.objectContaining({ text: "clip-59" }));

    fireEvent.change(screen.getByLabelText(uz.history.period), { target: { value: "all" } });
    expect(mocks.activityList).toHaveBeenLastCalledWith(expect.objectContaining({ sinceTs: null }));

    mocks.activityList.mockResolvedValueOnce({ items: [item(58)], more: false });
    fireEvent.click(await screen.findByRole("button", { name: uz.history.more }));
    expect(mocks.activityList).toHaveBeenLastCalledWith(expect.objectContaining({ beforeSeq: 59 }));
    expect(await screen.findByText("/Users/me/Movies/HAMZA/clip-58.gif")).toBeTruthy();
    expect(screen.queryByRole("button", { name: uz.history.more })).toBeNull();
  });
});
