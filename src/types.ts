// Mirrors the Rust types in src-tauri/src/settings.rs and wallpapers.rs (serde camelCase).
export type Kind = "video" | "image";
export type Fit = "cover" | "contain" | "fill";
export type Corner = "top-left" | "top-right" | "bottom-left" | "bottom-right";

export interface WidgetPlace {
  enabled: boolean;
  corner: Corner;
}

export interface Settings {
  wallpaperPath: string | null;
  kind: Kind | null;
  fit: Fit;
  muted: boolean;
  clock: WidgetPlace;
  stats: WidgetPlace;
  widgetsAllMonitors: boolean;
}

export interface WallpaperState {
  path: string | null;
  kind: Kind | null;
  fit: Fit;
  muted: boolean;
  paused: boolean;
  /** Corner to draw the widget in; null hides it. */
  clock: Corner | null;
  stats: Corner | null;
}

export interface AppStatus {
  settings: Settings;
  error: string | null;
}
