import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { applyState } from "./media";
import type { WallpaperState } from "./types";

const root = document.getElementById("root")!;
const apply = (s: WallpaperState) => applyState(root, s, convertFileSrc);

// Listen first, then ask for the current state, so no update sent in between is lost.
listen<WallpaperState>("wallpaper:state", (e) => apply(e.payload))
  .then(() => invoke<WallpaperState>("wallpaper_init"))
  .then(apply);
