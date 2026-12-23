import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { applyState } from "./media";
import type { WallpaperState } from "./types";
import { setWidgetsPaused } from "./widgets";

const root = document.getElementById("root")!;
const apply = (s: WallpaperState) => {
  applyState(root, s, convertFileSrc);
  setWidgetsPaused(s.paused);
};

// No WebView menu on the desktop (inline handlers in wallpaper.html would be blocked by the CSP).
document.addEventListener("contextmenu", (e) => e.preventDefault());
// `error` doesn't bubble, so catch it on the way down: the file was deleted or its drive removed.
root.addEventListener("error", () => void invoke("media_failed"), true);

// Listen first, then ask for the current state, so no update sent in between is lost.
listen<WallpaperState>("wallpaper:state", (e) => apply(e.payload))
  .then(() => invoke<WallpaperState>("wallpaper_init"))
  .then(apply);
