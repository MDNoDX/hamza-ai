import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  mediaPick: vi.fn(),
  mediaGif: vi.fn(),
  mediaNormalize: vi.fn(),
  mediaReveal: vi.fn(),
  mediaTranscribe: vi.fn(),
  mediaTranscribeCancel: vi.fn(),
}));
vi.mock("../ipc", () => ({ isTauri: () => true, ipc: mocks }));
vi.mock("../components/CapabilityPanel", () => ({ CapabilityPanel: () => null }));

import { I18nProvider, uz } from "../i18n";
import { AudioPage, GifPage, VideoPage } from "./MediaStudio";

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const video = {
  path: "/Users/me/Movies/clip.mov",
  name: "clip.mov",
  durationSeconds: 12.5,
  hasVideo: true,
  hasAudio: true,
  width: 1920,
  height: 1080,
  fps: 30,
};

const ui = (node: ReactNode) => render(<I18nProvider>{node}</I18nProvider>);

describe("Studio", () => {
  it("picks a video, makes a GIF with the chosen settings and reveals it", async () => {
    mocks.mediaPick.mockResolvedValue(video);
    mocks.mediaGif.mockResolvedValue({ output: "/Users/me/Movies/HAMZA/clip-gif.gif", bytes: 2_500_000 });
    mocks.mediaReveal.mockResolvedValue(null);
    ui(<GifPage />);
    fireEvent.click(screen.getByRole("button", { name: uz.studio.pick }));
    expect(await screen.findByText("clip.mov")).toBeTruthy();
    fireEvent.change(screen.getByLabelText(uz.studio.length), { target: { value: "3" } });
    fireEvent.change(screen.getByLabelText(uz.studio.width), { target: { value: "320" } });
    fireEvent.click(screen.getByRole("button", { name: uz.studio.make }));
    expect(mocks.mediaGif).toHaveBeenCalledWith(video.path, {
      startSeconds: 0,
      durationSeconds: 3,
      width: 320,
      fps: 12,
      loopForever: true,
    });
    fireEvent.click(await screen.findByRole("button", { name: uz.studio.reveal }));
    expect(mocks.mediaReveal).toHaveBeenCalledWith("/Users/me/Movies/HAMZA/clip-gif.gif");
  });

  it("refuses a file without the needed stream and shows core errors", async () => {
    mocks.mediaPick.mockResolvedValueOnce({ ...video, hasAudio: false });
    ui(<AudioPage />);
    fireEvent.click(screen.getByRole("button", { name: uz.studio.pick }));
    expect(await screen.findByText(uz.studio.wrongKind)).toBeTruthy();
    expect(screen.queryByRole("button", { name: uz.studio.make })).toBeNull();

    mocks.mediaPick.mockResolvedValueOnce(video);
    mocks.mediaNormalize.mockRejectedValueOnce({ code: "ffmpeg_missing", message: "x" });
    fireEvent.click(screen.getByRole("button", { name: uz.studio.pickOther }));
    fireEvent.click(await screen.findByRole("button", { name: uz.studio.make }));
    expect(mocks.mediaNormalize).toHaveBeenCalledWith(video.path, "m4a");
    expect(await screen.findByText(uz.errors.ffmpeg_missing)).toBeTruthy();
  });

  it("transcribes with progress, lists the new files and can stop", async () => {
    mocks.mediaPick.mockResolvedValue(video);
    let report: (p: { done: number; total: number }) => void = () => {};
    let finish: (v: unknown) => void = () => {};
    mocks.mediaTranscribe.mockImplementation(
      (_p: string, _l: boolean, _a: boolean, onProgress: typeof report) =>
        new Promise((resolve) => {
          report = onProgress;
          finish = resolve;
        }),
    );
    mocks.mediaTranscribeCancel.mockResolvedValue(true);
    ui(<VideoPage />);
    fireEvent.click(screen.getByRole("button", { name: uz.studio.pick }));
    fireEvent.click(await screen.findByLabelText(new RegExp(uz.studio.localOnly)));
    fireEvent.click(screen.getByRole("button", { name: uz.studio.transcribe }));
    expect(mocks.mediaTranscribe).toHaveBeenCalledWith(video.path, true, true, expect.any(Function));
    act(() => report({ done: 1, total: 3 }));
    expect(await screen.findByText("1 / 3 qism")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: uz.studio.stop }));
    expect(mocks.mediaTranscribeCancel).toHaveBeenCalled();
    act(() =>
      finish({
        srt: "/m/HAMZA/clip-subtitles.srt",
        text: "/m/HAMZA/clip-transcript.txt",
        video: null,
        videoError: "media_failed",
        cues: 4,
        characters: 120,
        preview: "Salom dunyo",
      }),
    );
    expect(await screen.findByText("Salom dunyo")).toBeTruthy();
    expect(screen.getByText(uz.studio.trackFailed)).toBeTruthy();
    expect(screen.getAllByRole("button", { name: uz.studio.reveal })).toHaveLength(2);
  });
});
