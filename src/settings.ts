import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import { open } from "@tauri-apps/plugin-dialog";
import { probeMedia } from "./probe";
import type { AppStatus, Corner, Fit, Kind, WidgetPlace } from "./types";

// Keep in step with VIDEO_EXTS / IMAGE_EXTS in src-tauri/src/settings.rs.
const EXTENSIONS = ["mp4", "m4v", "webm", "png", "jpg", "jpeg", "webp", "gif"];

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const name = $("current-name");
const kindLabel = $("current-kind");
const errorLine = $<HTMLParagraphElement>("error");
const fit = $<HTMLSelectElement>("fit");
const muted = $<HTMLInputElement>("muted");
const autostart = $<HTMLInputElement>("autostart");
const drop = $("drop");
const widgetsAll = $<HTMLInputElement>("widgets-all");
const widgetInputs = (["clock", "stats"] as const).map((w) => ({
  w,
  on: $<HTMLInputElement>(`${w}-on`),
  corner: $<HTMLSelectElement>(`${w}-corner`),
}));

function showError(message: string | null) {
  errorLine.textContent = message ?? "";
  errorLine.hidden = !message;
}

function render(st: AppStatus) {
  const path = st.settings.wallpaperPath;
  name.textContent = path ? path.split(/[\\/]/).pop()! : "No wallpaper set";
  name.title = path ?? "";
  kindLabel.textContent = st.settings.kind ? `(${st.settings.kind})` : "";
  fit.value = st.settings.fit;
  muted.checked = st.settings.muted;
  for (const { w, on, corner } of widgetInputs) {
    on.checked = st.settings[w].enabled;
    corner.value = st.settings[w].corner;
    corner.disabled = !on.checked;
  }
  widgetsAll.checked = st.settings.widgetsAllMonitors;
  showError(st.error);
}

async function apply(path: string) {
  try {
    showError(null);
    const kind = await invoke<Kind>("prepare_wallpaper", { path });
    await probeMedia(convertFileSrc(path), kind);
    render(await invoke<AppStatus>("set_wallpaper", { path }));
  } catch (e) {
    showError(e instanceof Error ? e.message : String(e)); // current wallpaper stays unchanged
  }
}

$("choose").addEventListener("click", async () => {
  const picked = await open({ multiple: false, directory: false, filters: [{ name: "Wallpapers", extensions: EXTENSIONS }] });
  if (typeof picked === "string") await apply(picked);
});

getCurrentWebview().onDragDropEvent((e) => {
  const p = e.payload;
  drop.classList.toggle("over", p.type === "enter" || p.type === "over");
  if (p.type === "drop" && p.paths.length) void apply(p.paths[0]);
});

type Change = { fit?: Fit; muted?: boolean; clock?: WidgetPlace; stats?: WidgetPlace; widgetsAllMonitors?: boolean };
async function updateSettings(change: Change) {
  try {
    render(await invoke<AppStatus>("update_settings", change));
  } catch (e) {
    showError(e instanceof Error ? e.message : String(e));
  }
}

fit.addEventListener("change", () => updateSettings({ fit: fit.value as Fit }));
muted.addEventListener("change", () => updateSettings({ muted: muted.checked }));
for (const { w, on, corner } of widgetInputs) {
  const send = () => updateSettings({ [w]: { enabled: on.checked, corner: corner.value as Corner } });
  on.addEventListener("change", send);
  corner.addEventListener("change", send);
}
widgetsAll.addEventListener("change", () => updateSettings({ widgetsAllMonitors: widgetsAll.checked }));
autostart.addEventListener("change", async () => {
  try {
    await (autostart.checked ? enable() : disable());
  } catch (e) {
    showError(String(e));
  }
  autostart.checked = await isEnabled();
});

listen<AppStatus>("settings:changed", (e) => render(e.payload));
invoke<AppStatus>("get_status").then(render);
isEnabled().then((on) => (autostart.checked = on));
