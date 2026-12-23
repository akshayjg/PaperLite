mod commands;
mod desktop;
mod geometry;
mod monitors;
mod occlusion;
mod settings;
mod state;
mod sysevents;
mod wallpapers;

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use sysevents::SysEvent;
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

/// Rebuilds the wallpaper windows once things settle (display changes arrive in bursts).
fn rebuild_debounced(app: &AppHandle) {
    static GEN: AtomicU64 = AtomicU64::new(0);
    let mine = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        if GEN.load(Ordering::SeqCst) == mine {
            wallpapers::rebuild(&app);
        }
    });
}

fn on_sys_event(app: &AppHandle, e: SysEvent) {
    match e {
        SysEvent::ExplorerRestarted | SysEvent::DisplayChanged => rebuild_debounced(app),
        other => eprintln!("[sysevents] {other:?}"), // consumed by auto-pause (Task 8)
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        desktop::refresh_desktop(); // best effort: never leave a frozen frame behind
        prev_hook(info);
    }));

    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .setup(|app| {
            let settings = settings::load(app.handle());
            let error = settings::resolve(&settings).err().map(|e| e.to_string());
            if let (None, Some(path)) = (&error, &settings.wallpaper_path) {
                let _ = app.asset_protocol_scope().allow_file(path);
            }
            app.manage(Mutex::new(state::AppState { settings, error, ..Default::default() }));
            wallpapers::refresh(app.handle());
            let handle = app.handle().clone();
            sysevents::start(move |e| on_sys_event(&handle, e));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            wallpapers::wallpaper_init,
            commands::get_status,
            commands::prepare_wallpaper,
            commands::set_wallpaper,
            commands::update_settings,
        ])
        .on_window_event(|window, event| {
            // TEMP (replaced in Task 9): closing settings quits.
            if window.label() == "main" && matches!(event, WindowEvent::CloseRequested { .. }) {
                window.app_handle().exit(0);
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                wallpapers::destroy_all(app);
                desktop::refresh_desktop();
            }
        });
}
