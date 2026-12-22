import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ voiceSettings: vi.fn(), voiceSetAsr: vi.fn(), voiceSetWake: vi.fn() }));
vi.mock("../ipc", () => ({
  isTauri: () => true,
  ipc: { voiceSettings: mocks.voiceSettings, voiceSetAsr: mocks.voiceSetAsr, voiceSetWake: mocks.voiceSetWake },
}));

import { I18nProvider, uz } from "../i18n";
import { VoiceCard } from "./VoiceCard";

afterEach(cleanup);

const FLASH = {
  provider: "gemini",
  providerName: "Google Gemini (OpenAI-compatible)",
  model: "gemini-3.8-flash",
  modelName: "Gemini 3.8 Flash",
  cloud: true,
  keyPresent: false,
  mayTrainOnData: true,
};

describe("VoiceCard", () => {
  it("is off by default, warns about cloud, training and a missing key, and saves the choice", async () => {
    mocks.voiceSettings.mockResolvedValue({ asr: null, options: [FLASH], wake: false, wakeAvailable: false, tts: null, ttsOptions: [] });
    mocks.voiceSetAsr.mockResolvedValue({
      asr: { provider: "gemini", model: "gemini-3.8-flash" },
      options: [FLASH],
      wake: false,
      wakeAvailable: false,
      tts: null,
      ttsOptions: [],
    });
    render(
      <I18nProvider>
        <VoiceCard />
      </I18nProvider>,
    );
    const off = (await screen.findAllByLabelText(uz.voice.off)) as HTMLInputElement[];
    expect(off.every((r) => r.checked)).toBe(true);
    expect(screen.getByText(uz.voice.ttsLabel)).toBeTruthy();
    expect(screen.getByText(uz.voice.cloudNote)).toBeTruthy();
    expect(screen.getByText(uz.voice.trains)).toBeTruthy();
    expect(screen.getByText(uz.voice.noKey)).toBeTruthy();
    fireEvent.click(screen.getByLabelText(/Gemini 3\.8 Flash/));
    expect(mocks.voiceSetAsr).toHaveBeenCalledWith({ provider: "gemini", model: "gemini-3.8-flash" });
    expect(((await screen.findByLabelText(/Gemini 3\.8 Flash/)) as HTMLInputElement).checked).toBe(true);
  });

  it("offers the wake phrase only with speech-to-text on this Mac", async () => {
    const view = { asr: null, options: [], tts: null, ttsOptions: [] };
    mocks.voiceSettings.mockResolvedValueOnce({ ...view, wake: false, wakeAvailable: false });
    const first = render(
      <I18nProvider>
        <VoiceCard />
      </I18nProvider>,
    );
    expect(((await screen.findByLabelText(uz.voice.wake)) as HTMLInputElement).disabled).toBe(true);
    expect(screen.getByText(uz.voice.wakeNeedsLocal)).toBeTruthy();
    first.unmount();
    mocks.voiceSettings.mockResolvedValueOnce({ ...view, wake: false, wakeAvailable: true });
    mocks.voiceSetWake.mockResolvedValue({ ...view, wake: true, wakeAvailable: true });
    render(
      <I18nProvider>
        <VoiceCard />
      </I18nProvider>,
    );
    fireEvent.click(await screen.findByLabelText(uz.voice.wake));
    expect(mocks.voiceSetWake).toHaveBeenCalledWith(true);
    expect(await screen.findByText(uz.voice.wakeHint)).toBeTruthy();
  });
});
