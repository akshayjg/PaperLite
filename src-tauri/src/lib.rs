mod commands;
mod desktop;
mod geometry;
mod monitors;
mod occlusion;
mod occlusion_win;
mod settings;
mod state;
mod stats;
mod sysevents;
mod tray;
mod updater;
mod wallpapers;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use sysevents::SysEvent;
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

/// Rebuilds the wallpaper windows once things settle (display changes arrive in bursts),
/// but only if Explorer restarted or the monitors changed.
fn rebuild_debounced(app: &AppHandle, explorer_restarted: bool) {
    static GEN: AtomicU64 = AtomicU64::new(0);
    // Sticky across the burst, so a later DisplayChanged can't hide an Explorer restart.
    static EXPLORER: AtomicBool = AtomicBool::new(false);
    if explorer_restarted {
        EXPLORER.store(true, Ordering::SeqCst);
    }
    let mine = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        if GEN.load(Ordering::SeqCst) != mine {
            return;
        }
        let explorer = EXPLORER.swap(false, Ordering::SeqCst);
        let stored = app.state::<Mutex<state::AppState>>().lock().unwrap().monitors.clone();
        if wallpapers::needs_rebuild(explorer, &stored, &monitors::list()) {
            wallpapers::rebuild(&app);
        }
    });
}

fn on_sys_event(app: &AppHandle, e: SysEvent) {
    let set_sys = |f: &dyn Fn(&mut state::AppState)| {
        f(&mut app.state::<Mutex<state::AppState>>().lock().unwrap());
        occlusion_win::tick();
    };
    match e {
        SysEvent::ExplorerRestarted => rebuild_debounced(app, true),
        SysEvent::DisplayChanged => rebuild_debounced(app, false),
        SysEvent::Locked(b) => set_sys(&|s| s.sys.locked = b),
        SysEvent::DisplayOn(b) => set_sys(&|s| s.sys.display_off = !b),
        // Re-send state: applyState calls play() on unpaused videos, restarting any frozen by sleep.
        SysEvent::Resumed => wallpapers::broadcast(app),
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
        // Must be first: a second launch just opens the running instance's settings.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| tray::show_settings(app)))
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .setup(|app| {
            let settings = settings::load(app.handle());
            let error = settings::resolve(&settings).err().map(|e| e.to_string());
            if let (None, Some(path)) = (&error, &settings.wallpaper_path) {
                let _ = app.asset_protocol_scope().allow_file(path);
            }
            let first_run_or_broken = settings.wallpaper_path.is_none() || error.is_some();
            app.manage(Mutex::new(state::AppState { settings, error, ..Default::default() }));
            tray::create(app.handle())?;
            if first_run_or_broken {
                tray::show_settings(app.handle());
            }
            wallpapers::refresh(app.handle());
            let handle = app.handle().clone();
            sysevents::start(move |e| on_sys_event(&handle, e));
            occlusion_win::start(app.handle().clone());
            updater::start(app.handle().clone());
            stats::start(app.handle().clone()); // SPIKE: widgets
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            wallpapers::wallpaper_init,
            wallpapers::media_failed,
            commands::get_status,
            commands::prepare_wallpaper,
            commands::set_wallpaper,
            commands::update_settings,
        ])
        .on_window_event(|window, event| {
            // Closing settings only hides it; the wallpaper keeps running (Quit is in the tray).
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                if wallpapers::destroy_all(app) > 0 {
                    desktop::refresh_desktop();
                }
            }
        });
}
