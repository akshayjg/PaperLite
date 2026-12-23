use crate::{desktop, monitors, state::AppState};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const PREFIX: &str = "wallpaper-";

/// Tauri's defaults plus CalculateNativeWinOcclusion off: behind the icons WebView2 thinks it is
/// covered and stops painting (white). Must match `additionalBrowserArgs` of `main` in tauri.conf.json,
/// because all webviews share one WebView2 environment.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion";

/// Labels are `wallpaper-{monitor}-{generation}`: a fresh generation per rebuild, because
/// destroy() is asynchronous and the old label would still be taken.
pub fn monitor_index(label: &str) -> Option<usize> {
    label.strip_prefix(PREFIX)?.split('-').next()?.parse().ok()
}

pub fn destroy_all(app: &AppHandle) {
    for (label, w) in app.webview_windows() {
        if label.starts_with(PREFIX) {
            let _ = w.destroy();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monitor_index_from_label() {
        assert_eq!(monitor_index("wallpaper-0-1"), Some(0));
        assert_eq!(monitor_index("wallpaper-2-17"), Some(2));
        assert_eq!(monitor_index("main"), None);
        assert_eq!(monitor_index("wallpaper-x-1"), None);
    }
}

/// Recreates one wallpaper window per monitor and attaches each behind the desktop icons.
pub fn rebuild(app: &AppHandle) {
    static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let generation = GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    destroy_all(app);
    let monitors = monitors::list();
    {
        let state = app.state::<Mutex<AppState>>();
        let mut s = state.lock().unwrap();
        s.paused = vec![false; monitors.len()];
        s.monitors = monitors.clone();
    }
    for (i, m) in monitors.into_iter().enumerate() {
        let built = WebviewWindowBuilder::new(app, format!("{PREFIX}{i}-{generation}"),WebviewUrl::App("wallpaper.html".into()))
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
