// Mirrors the Rust types in src-tauri/src/settings.rs and wallpapers.rs (serde camelCase).
export type Kind = "video" | "image";
export type Fit = "cover" | "contain" | "fill";

export interface Settings {
  wallpaperPath: string | null;
  kind: Kind | null;
  fit: Fit;
  muted: boolean;
}

export interface WallpaperState {
  path: string | null;
  kind: Kind | null;
  fit: Fit;
  muted: boolean;
  paused: boolean;
}

export interface AppStatus {
  settings: Settings;
  error: string | null;
}
