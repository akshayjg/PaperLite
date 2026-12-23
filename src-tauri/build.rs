fn main() {
    // Each window may call only the app commands its capability grants.
    let commands = &["wallpaper_init", "media_failed", "get_status", "prepare_wallpaper", "set_wallpaper", "update_settings"];
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(commands)))
        .expect("failed to run tauri-build");
}
