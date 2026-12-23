import type { Kind } from "./types";

export const VIDEO_ERROR = "This video can't play on this PC. Try an H.264 MP4 or a WebM file.";
export const IMAGE_ERROR = "This image can't be opened.";

/** Resolves once the WebView can actually decode `src`; rejects with a readable message otherwise. */
export function probeMedia(src: string, kind: Kind, timeoutMs = 10000): Promise<void> {
  return new Promise((resolve, reject) => {
    const message = kind === "video" ? VIDEO_ERROR : IMAGE_ERROR;
    const el = document.createElement(kind === "video" ? "video" : "img");
    const done = (ok: boolean) => {
      clearTimeout(timer);
      el.removeAttribute("src"); // stop any download
      if (ok) resolve();
      else reject(new Error(message));
    };
    const timer = setTimeout(() => done(false), timeoutMs);
    // A video counts only if a picture decodes: HEVC + AAC without the HEVC extension loads audio only.
    el.addEventListener(
      kind === "video" ? "loadeddata" : "load",
      () => done(!(el instanceof HTMLVideoElement) || el.videoWidth > 0),
      { once: true },
    );
    el.addEventListener("error", () => done(false), { once: true });
    if (el instanceof HTMLVideoElement) {
      el.muted = true;
      el.preload = "auto";
    }
    el.setAttribute("src", src);
  });
}
