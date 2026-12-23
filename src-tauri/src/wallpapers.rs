use crate::settings::{self, Fit, Kind};
use crate::{desktop, monitors, state::AppState};
use serde::Serialize;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const PREFIX: &str = "wallpaper-";

/// Serializes rebuild/refresh: two interleaved rebuilds could leave two windows on a monitor.
static REBUILD: Mutex<()> = Mutex::new(());
/// Generation of the current set of windows; older ones may linger until destroy() completes.
static GENERATION: AtomicU64 = AtomicU64::new(0);
static ATTACH_FAILURES: AtomicU32 = AtomicU32::new(0);
static RETRY_PENDING: AtomicBool = AtomicBool::new(false);

const ATTACH_FAILED: &str = "Couldn't place the wallpaper behind the desktop icons. Choose the file again or restart PaperLite to retry.";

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
    let (settings, error) = {
        let state = app.state::<Mutex<AppState>>();
        let s = state.lock().unwrap();
        (s.settings.clone(), s.error.is_some())
    };
    // The disk check runs without the lock (a slow network path must not freeze the UI).
    !error && matches!(settings::resolve(&settings), Ok(Some(_)))
}

/// Labels are `wallpaper-{monitor}-{generation}`: a fresh generation per rebuild, because
/// destroy() is asynchronous and the old label would still be taken.
pub fn monitor_index(label: &str) -> Option<usize> {
    label.strip_prefix(PREFIX)?.split('-').next()?.parse().ok()
}

pub fn label_generation(label: &str) -> Option<u64> {
    label.strip_prefix(PREFIX)?.split_once('-')?.1.parse().ok()
}

/// After `failures` consecutive attach failures: wait and retry, or give up (None).
pub fn attach_retry_delay(failures: u32) -> Option<Duration> {
    (failures <= 5).then_some(Duration::from_secs(2))
}

fn current_windows(app: &AppHandle) -> Vec<(String, WebviewWindow)> {
    let generation = GENERATION.load(Ordering::SeqCst);
    app.webview_windows().into_iter().filter(|(l, _)| label_generation(l) == Some(generation)).collect()
}

/// Sends each current wallpaper window its state.
pub fn broadcast(app: &AppHandle) {
    let windows = current_windows(app);
    let state = app.state::<Mutex<AppState>>();
    let s = state.lock().unwrap();
    for (label, _) in windows {
        if let Some(i) = monitor_index(&label) {
            let _ = app.emit_to(label.as_str(), "wallpaper:state", state_for(&s, i));
        }
    }
}

/// Brings windows in line with the settings: rebuild if the set of windows is wrong, else broadcast.
pub fn refresh(app: &AppHandle) {
    let _guard = REBUILD.lock().unwrap();
    if !active(app) {
        if destroy_all(app) > 0 {
            desktop::refresh_desktop();
        }
        return;
    }
    let n = current_windows(app).len();
    if n == 0 || n != monitors::list().len() {
        rebuild_locked(app);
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

/// Destroys every wallpaper window; returns how many there were.
pub fn destroy_all(app: &AppHandle) -> usize {
    let mut n = 0;
    for (label, w) in app.webview_windows() {
        if label.starts_with(PREFIX) {
            let _ = w.destroy();
            n += 1;
        }
    }
    n
}

fn on_attach_failed(app: &AppHandle) {
    let failures = ATTACH_FAILURES.fetch_add(1, Ordering::SeqCst) + 1;
    match attach_retry_delay(failures) {
        Some(delay) => {
            if RETRY_PENDING.swap(true, Ordering::SeqCst) {
                return; // another monitor already scheduled this retry
            }
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(delay);
                RETRY_PENDING.store(false, Ordering::SeqCst);
                rebuild(&app);
            });
        }
        None => {
            ATTACH_FAILURES.store(0, Ordering::SeqCst); // a later user action starts a fresh cycle
            let status = {
                let state = app.state::<Mutex<AppState>>();
                let mut s = state.lock().unwrap();
                s.error = Some(ATTACH_FAILED.into());
                crate::commands::AppStatus { settings: s.settings.clone(), error: s.error.clone() }
            };
            let _ = app.emit_to("main", "settings:changed", &status);
            let _ = destroy_all(app);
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

    // Review fix 2: only windows of the latest rebuild count; destroyed ones linger briefly.
    #[test]
    fn generation_from_label() {
        assert_eq!(label_generation("wallpaper-0-1"), Some(1));
        assert_eq!(label_generation("wallpaper-2-17"), Some(17));
        assert_eq!(label_generation("main"), None);
        assert_eq!(label_generation("wallpaper-3"), None);
    }

    // Review fix 3: a failed attach retries a few times, then gives up with an error.
    #[test]
    fn attach_retries_then_gives_up() {
        for failures in 1..=5 {
            assert_eq!(attach_retry_delay(failures), Some(std::time::Duration::from_secs(2)), "{failures}");
        }
        assert_eq!(attach_retry_delay(6), None);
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
    let _guard = REBUILD.lock().unwrap();
    rebuild_locked(app);
}

fn rebuild_locked(app: &AppHandle) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let removed = destroy_all(app);
    if !active(app) {
        if removed > 0 {
            desktop::refresh_desktop();
        }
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
        let built = WebviewWindowBuilder::new(app, format!("{PREFIX}{i}-{generation}"), WebviewUrl::App("wallpaper.html".into()))
            .title("PaperLite wallpaper")
            .decorations(false)
            .skip_taskbar(true)
            .resizable(false)
            .shadow(false)
            .focused(false) // never steal focus, even before attach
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
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            // A newer rebuild may already have replaced this window.
            if label_generation(w.label()) != Some(GENERATION.load(Ordering::SeqCst)) {
                return;
            }
            let Ok(h) = w.hwnd() else { return };
            match desktop::attach(h.0 as isize, m.rect) {
                Ok(()) => ATTACH_FAILURES.store(0, Ordering::SeqCst),
                Err(e) => {
                    eprintln!("[wallpapers] attach {i}: {e}");
                    let _ = w.destroy(); // don't leave a playing window off-screen
                    on_attach_failed(&handle);
                }
            }
        });
    }
    crate::occlusion_win::tick(); // new windows start unpaused; re-check right away
}
