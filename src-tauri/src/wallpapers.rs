use crate::{desktop, monitors, state::AppState};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const PREFIX: &str = "wallpaper-";

/// Tauri's defaults plus CalculateNativeWinOcclusion off: behind the icons WebView2 thinks it is
/// covered and stops painting (white). Must match `additionalBrowserArgs` of `main` in tauri.conf.json,
/// because all webviews share one WebView2 environment.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion";

pub fn destroy_all(app: &AppHandle) {
    for (label, w) in app.webview_windows() {
        if label.starts_with(PREFIX) {
            let _ = w.destroy();
        }
    }
}

/// Recreates one wallpaper window per monitor and attaches each behind the desktop icons.
pub fn rebuild(app: &AppHandle) {
    destroy_all(app);
    let monitors = monitors::list();
    {
        let state = app.state::<Mutex<AppState>>();
        let mut s = state.lock().unwrap();
        s.paused = vec![false; monitors.len()];
        s.monitors = monitors.clone();
    }
    for (i, m) in monitors.into_iter().enumerate() {
        let built = WebviewWindowBuilder::new(app, format!("{PREFIX}{i}"), WebviewUrl::App("wallpaper.html".into()))
            .title("PaperLite wallpaper")
            .decorations(false)
            .skip_taskbar(true)
            .resizable(false)
            .shadow(false)
            // Created visible: a hidden WebView2 never paints, and Tauri's show() would re-apply
            // its own window style and undo the attach. Never call show()/hide() on these windows.
            .visible(true)
            .position(-32000.0, -32000.0) // off-screen until attach() moves it behind the icons
            .additional_browser_args(BROWSER_ARGS)
            .build();
        let w = match built {
            Ok(w) => w,
            Err(e) => {
                eprintln!("[wallpapers] create {i}: {e}");
                continue;
            }
        };
        let Ok(h) = w.hwnd() else { continue };
        let h = h.0 as isize;
        let _ = app.run_on_main_thread(move || {
            if let Err(e) = desktop::attach(h, m.rect) {
                eprintln!("[wallpapers] attach {i}: {e}");
            }
        });
    }
}
