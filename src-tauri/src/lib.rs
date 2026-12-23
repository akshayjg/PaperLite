mod desktop;
mod geometry;
mod monitors;
mod settings;
mod state;
mod wallpapers;

use std::sync::Mutex;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::default().build())
        .setup(|app| {
            let settings = settings::load(app.handle());
            let error = settings::resolve(&settings).err().map(|e| e.to_string());
            app.manage(Mutex::new(state::AppState { settings, error, ..Default::default() }));
            wallpapers::rebuild(app.handle());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
