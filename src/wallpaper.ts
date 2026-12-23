import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { applyState } from "./media";
import type { WallpaperState } from "./types";

const root = document.getElementById("root")!;
const apply = (s: WallpaperState) => applyState(root, s, convertFileSrc);

invoke<WallpaperState>("wallpaper_init").then(apply);
listen<WallpaperState>("wallpaper:state", (e) => apply(e.payload));
