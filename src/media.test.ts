import { beforeEach, describe, expect, it, vi } from "vitest";
import { applyState } from "./media";
import type { WallpaperState } from "./types";

const toSrc = (p: string) => "asset://" + p;
const base: WallpaperState = { path: "C:/a.mp4", kind: "video", fit: "cover", muted: true, paused: false, clock: null, stats: null };

let root: HTMLElement;
let play: ReturnType<typeof vi.spyOn>;
let pause: ReturnType<typeof vi.spyOn>;

beforeEach(() => {
  root = document.createElement("div");
  play = vi.spyOn(HTMLMediaElement.prototype, "play").mockImplementation(() => Promise.resolve());
  pause = vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
});

describe("applyState", () => {
  it("video: one <video> with loop, muted, playsinline and object-fit", () => {
    applyState(root, base, toSrc);
    const v = root.querySelector("video")!;
    expect(root.children.length).toBe(1);
    expect(v.loop).toBe(true);
    expect(v.muted).toBe(true);
    expect(v.playsInline).toBe(true);
    expect(v.style.objectFit).toBe("cover");
    expect(v.getAttribute("src")).toBe("asset://C:/a.mp4");
  });

  it("image: one <img> with object-fit contain", () => {
    applyState(root, { ...base, path: "C:/a.gif", kind: "image", fit: "contain" }, toSrc);
    const img = root.querySelector("img")!;
    expect(root.children.length).toBe(1);
    expect(img.getAttribute("src")).toBe("asset://C:/a.gif");
    expect(img.style.objectFit).toBe("contain");
  });

  it("switching video -> image removes the video", () => {
    applyState(root, base, toSrc);
    applyState(root, { ...base, path: "C:/a.png", kind: "image" }, toSrc);
    expect(root.querySelector("video")).toBeNull();
    expect(root.querySelectorAll("img").length).toBe(1);
  });

  it("changing only fit keeps the same element (no restart)", () => {
    applyState(root, base, toSrc);
    const before = root.firstElementChild;
    applyState(root, { ...base, fit: "fill" }, toSrc);
    expect(root.firstElementChild).toBe(before);
    expect((before as HTMLVideoElement).style.objectFit).toBe("fill");
  });

  it("path null empties root", () => {
    applyState(root, base, toSrc);
    applyState(root, { ...base, path: null, kind: null }, toSrc);
    expect(root.children.length).toBe(0);
  });

  it("paused video calls pause(); unpaused calls play()", () => {
    applyState(root, { ...base, paused: true }, toSrc);
    expect(pause).toHaveBeenCalled();
    play.mockClear();
    applyState(root, { ...base, paused: false }, toSrc);
    expect(play).toHaveBeenCalled();
  });

  it("paused image is visibility:hidden; unpaused visible", () => {
    const img = { ...base, path: "C:/a.gif", kind: "image" as const };
    applyState(root, { ...img, paused: true }, toSrc);
    expect(root.querySelector("img")!.style.visibility).toBe("hidden");
    applyState(root, { ...img, paused: false }, toSrc);
    expect(root.querySelector("img")!.style.visibility).toBe("visible");
  });

  it("muted false sets video.muted false", () => {
    applyState(root, { ...base, muted: false }, toSrc);
    expect(root.querySelector("video")!.muted).toBe(false);
  });
});
