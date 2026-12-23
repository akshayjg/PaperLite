use crate::settings::{self, Fit, Kind};
use crate::{desktop, monitors, state::AppState};
use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub const PREFIX: &str = "wallpaper-";

/// Everything one wallpaper page needs; sent whole on every change.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperState {
    pub path: Option<String>,
    pub kind: Option<Kind>,
    pub fit: Fit,
    pub muted: bool,
    pub paused: bool,
}

pub fn state_for(s: &AppState, index: usize) -> WallpaperState {
    let ok = s.error.is_none();
    let primary = s.monitors.get(index).is_some_and(|m| m.primary);
    WallpaperState {
        path: s.settings.wallpaper_path.clone().filter(|_| ok),
        kind: s.settings.kind.filter(|_| ok),
        fit: s.settings.fit,
        // Only the primary monitor plays sound, so audio isn't doubled out of sync.
        muted: s.settings.muted || !primary,
        paused: s.manual_pause || s.paused.get(index) == Some(&true),
    }
}

fn active(app: &AppHandle) -> bool {
    let state = app.state::<Mutex<AppState>>();
    let s = state.lock().unwrap();
    s.error.is_none() && matches!(settings::resolve(&s.settings), Ok(Some(_)))
}

/// Sends each wallpaper window its current state.
pub fn broadcast(app: &AppHandle) {
    let state = app.state::<Mutex<AppState>>();
    let s = state.lock().unwrap();
    for label in app.webview_windows().into_keys() {
        if let Some(i) = monitor_index(&label) {
            let _ = app.emit_to(label.as_str(), "wallpaper:state", state_for(&s, i));
        }
    }
}

/// Brings windows in line with the settings: rebuild if the set of windows is wrong, else broadcast.
pub fn refresh(app: &AppHandle) {
    if !active(app) {
        destroy_all(app);
        desktop::refresh_desktop();
        return;
    }
    let windows = app.webview_windows().keys().filter(|l| l.starts_with(PREFIX)).count();
    if windows == 0 || windows != monitors::list().len() {
        rebuild(app);
    } else {
        broadcast(app);
    }
}

#[tauri::command]
pub fn wallpaper_init(window: tauri::WebviewWindow, state: tauri::State<Mutex<AppState>>) -> WallpaperState {
    let s = state.lock().unwrap();
    state_for(&s, monitor_index(window.label()).unwrap_or(usize::MAX))
}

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

    use crate::geometry::Rect;
    use crate::monitors::Monitor;
    use crate::settings::{Fit, Kind, Settings};

    fn app_state(muted: bool) -> AppState {
        let r = Rect { left: 0, top: 0, right: 10, bottom: 10 };
        AppState {
            settings: Settings { wallpaper_path: Some("C:/a.mp4".into()), kind: Some(Kind::Video), fit: Fit::Contain, muted },
            error: None,
            monitors: vec![Monitor { rect: r, primary: true }, Monitor { rect: r, primary: false }],
            manual_pause: false,
            paused: vec![false, false],
            ..Default::default()
        }
    }

    #[test]
    fn primary_follows_mute_setting_secondary_always_muted() {
        let s = app_state(false);
        assert!(!state_for(&s, 0).muted);
        assert!(state_for(&s, 1).muted);
        assert!(state_for(&app_state(true), 0).muted);
    }

    #[test]
    fn passes_path_kind_and_fit() {
        let w = state_for(&app_state(true), 0);
        assert_eq!(w.path.as_deref(), Some("C:/a.mp4"));
        assert_eq!(w.kind, Some(Kind::Video));
        assert_eq!(w.fit, Fit::Contain);
    }

    #[test]
    fn manual_pause_pauses_every_monitor() {
        let mut s = app_state(true);
        s.manual_pause = true;
        assert!(state_for(&s, 0).paused && state_for(&s, 1).paused);
    }

    #[test]
    fn auto_pause_is_per_monitor() {
        let mut s = app_state(true);
        s.paused = vec![false, true];
        assert!(!state_for(&s, 0).paused);
        assert!(state_for(&s, 1).paused);
        assert!(!state_for(&s, 5).paused); // unknown index: not paused
    }

    #[test]
    fn error_hides_the_wallpaper() {
        let mut s = app_state(true);
        s.error = Some("Wallpaper file not found: C:/a.mp4".into());
        let w = state_for(&s, 0);
        assert_eq!((w.path, w.kind), (None, None));
    }

    #[test]
    fn wallpaper_state_json_is_camel_case() {
        let v = serde_json::to_value(state_for(&app_state(true), 0)).unwrap();
        assert_eq!(v, serde_json::json!({"path":"C:/a.mp4","kind":"video","fit":"contain","muted":true,"paused":false}));
    }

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
    if !active(app) {
        desktop::refresh_desktop();
        return;
    }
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
    crate::occlusion_win::tick(); // new windows start unpaused; re-check right away
}
