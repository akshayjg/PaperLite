import type { WallpaperState } from "./types";

/** Renders `s` into `root`, reusing the current element when only fit/mute/pause changed. */
export function applyState(root: HTMLElement, s: WallpaperState, toSrc: (path: string) => string): void {
  if (!s.path || !s.kind) {
    root.replaceChildren();
    return;
  }
  const src = toSrc(s.path);
  const tag = s.kind === "video" ? "VIDEO" : "IMG";
  let el = root.firstElementChild as HTMLVideoElement | HTMLImageElement | null;
  if (!el || el.tagName !== tag || el.getAttribute("src") !== src) {
    el = document.createElement(s.kind === "video" ? "video" : "img");
    el.style.width = "100%";
    el.style.height = "100%";
    el.style.display = "block";
    if (el instanceof HTMLVideoElement) {
      el.autoplay = true;
      el.loop = true;
      el.playsInline = true;
      el.muted = true; // set before src so autoplay is allowed
    }
    el.setAttribute("src", src);
    root.replaceChildren(el);
  }
  el.style.objectFit = s.fit;

  if (el instanceof HTMLVideoElement) {
    el.muted = s.muted;
    if (s.paused) el.pause();
    else el.play().catch(() => {}); // also restarts a video frozen by sleep/resume
  } else {
    // An <img> GIF can't be paused, so hide it; nobody sees the desktop while paused anyway.
    el.style.visibility = s.paused ? "hidden" : "visible";
  }
}
