import { afterEach, describe, expect, it, vi } from "vitest";
import { probeMedia, VIDEO_ERROR, IMAGE_ERROR } from "./probe";

/** Returns the media element probeMedia creates, so the test can fire its events. */
function captureCreated(): () => HTMLElement {
  let el: HTMLElement | undefined;
  const real = document.createElement.bind(document);
  vi.spyOn(document, "createElement").mockImplementation((tag: string) => (el = real(tag)));
  return () => el!;
}

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("probeMedia", () => {
  it("video resolves once a frame decodes", async () => {
    const created = captureCreated();
    const p = probeMedia("asset://a.mp4", "video");
    Object.defineProperty(created(), "videoWidth", { value: 1920 });
    created().dispatchEvent(new Event("loadeddata"));
    await expect(p).resolves.toBeUndefined();
  });

  // Review fix 5: e.g. HEVC + AAC without the HEVC extension loads the audio only.
  it("video with no decodable picture (videoWidth 0) rejects", async () => {
    const created = captureCreated();
    const p = probeMedia("asset://hevc.mp4", "video");
    created().dispatchEvent(new Event("loadeddata"));
    await expect(p).rejects.toThrow(VIDEO_ERROR);
  });

  it("video rejects with the codec message on error", async () => {
    const created = captureCreated();
    const p = probeMedia("asset://a.mp4", "video");
    created().dispatchEvent(new Event("error"));
    await expect(p).rejects.toThrow(VIDEO_ERROR);
  });

  it("image resolves on load and rejects on error", async () => {
    let created = captureCreated();
    const ok = probeMedia("asset://a.png", "image");
    created().dispatchEvent(new Event("load"));
    await expect(ok).resolves.toBeUndefined();

    vi.restoreAllMocks();
    created = captureCreated();
    const bad = probeMedia("asset://b.png", "image");
    created().dispatchEvent(new Event("error"));
    await expect(bad).rejects.toThrow(IMAGE_ERROR);
  });

  it("rejects when nothing happens before the timeout", async () => {
    vi.useFakeTimers();
    captureCreated();
    const p = probeMedia("asset://slow.mp4", "video", 1000);
    vi.advanceTimersByTime(1001);
    await expect(p).rejects.toThrow(VIDEO_ERROR);
  });

  it("uses the given src", () => {
    const created = captureCreated();
    void probeMedia("asset://x.webm", "video").catch(() => {});
    expect(created().getAttribute("src")).toBe("asset://x.webm");
  });
});
