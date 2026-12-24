use crate::settings::{self, Corner, Fit, Kind, WidgetPlace};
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
    /// Corner to draw the clock in; None hides it.
    pub clock: Option<Corner>,
    pub stats: Option<Corner>,
}

pub fn state_for(s: &AppState, index: usize) -> WallpaperState {
    let ok = s.error.is_none();
    let primary = s.monitors.get(index).is_some_and(|m| m.primary);
    let widget = |w: WidgetPlace| (w.enabled && (primary || s.settings.widgets_all_monitors)).then_some(w.corner);
    WallpaperState {
        path: s.settings.wallpaper_path.clone().filter(|_| ok),
        kind: s.settings.kind.filter(|_| ok),
        fit: s.settings.fit,
        // Only the primary monitor plays sound, so audio isn't doubled out of sync.
        muted: s.settings.muted || !primary,
        paused: s.manual_pause || s.paused.get(index) == Some(&true),
        clock: widget(s.settings.clock),
        stats: widget(s.settings.stats),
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

/// After a display event: rebuild (restarting the video) only if Explorer restarted or the
/// monitors changed. A taskbar move changes only the work area, which the windows don't use.
pub fn needs_rebuild(explorer_restarted: bool, stored: &[crate::monitors::Monitor], current: &[crate::monitors::Monitor]) -> bool {
    explorer_restarted || stored != current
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

/// Sends one payload to every current wallpaper window.
pub fn emit_to_current<S: Serialize + Clone>(app: &AppHandle, event: &str, payload: S) {
    for (label, _) in current_windows(app) {
        let _ = app.emit_to(label.as_str(), event, payload.clone());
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
            report_error(app, ATTACH_FAILED.into());
            let _ = destroy_all(app);
        }
    }
}

/// Stores `error` and tells the settings window.
fn report_error(app: &AppHandle, error: String) {
    let status = {
        let state = app.state::<Mutex<AppState>>();
        let mut s = state.lock().unwrap();
        s.error = Some(error);
        crate::commands::AppStatus { settings: s.settings.clone(), error: s.error.clone() }
    };
    let _ = app.emit_to("main", "settings:changed", &status);
}

/// The error to show after a wallpaper page reports a media error, if the file is now gone
/// (deleted, USB unplugged). None if already reported or the file is still there.
pub fn media_failure(settings: &settings::Settings, already_errored: bool) -> Option<String> {
    if already_errored {
        return None;
    }
    settings::resolve(settings).err().map(|e| e.to_string())
}

/// Called by a wallpaper page when its <video>/<img> fires `error` at runtime.
#[tauri::command]
pub async fn media_failed(app: AppHandle) {
    let (settings, errored) = {
        let state = app.state::<Mutex<AppState>>();
        let s = state.lock().unwrap();
        (s.settings.clone(), s.error.is_some())
    };
    // The disk check runs without the lock (a slow network path must not freeze the UI).
    if let Some(error) = media_failure(&settings, errored) {
        report_error(&app, error);
        refresh(&app); // the error makes the wallpaper inactive: removes the windows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::geometry::Rect;
    use crate::monitors::Monitor;
    use crate::settings::{Corner, Fit, Kind, Settings};

    fn app_state(muted: bool) -> AppState {
        let r = Rect { left: 0, top: 0, right: 10, bottom: 10 };
        AppState {
            settings: Settings { wallpaper_path: Some("C:/a.mp4".into()), kind: Some(Kind::Video), fit: Fit::Contain, muted, ..Default::default() },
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
        assert_eq!(v, serde_json::json!({"path":"C:/a.mp4","kind":"video","fit":"contain","muted":true,"paused":false,
            "clock":"top-right","stats":"bottom-right"}));
    }

    #[test]
    fn widgets_only_on_primary_by_default() {
        let s = app_state(true);
        assert_eq!((state_for(&s, 0).clock, state_for(&s, 0).stats), (Some(Corner::TopRight), Some(Corner::BottomRight)));
        assert_eq!((state_for(&s, 1).clock, state_for(&s, 1).stats), (None, None));
    }

    #[test]
    fn widgets_on_every_monitor_when_asked() {
        let mut s = app_state(true);
        s.settings.widgets_all_monitors = true;
        assert_eq!(state_for(&s, 1).clock, Some(Corner::TopRight));
    }

    #[test]
    fn widget_off_is_hidden_and_corner_follows_setting() {
        let mut s = app_state(true);
        s.settings.clock.enabled = false;
        s.settings.stats.corner = Corner::TopLeft;
        assert_eq!(state_for(&s, 0).clock, None);
        assert_eq!(state_for(&s, 0).stats, Some(Corner::TopLeft));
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

    // Deferred fix 1: a taskbar move leaves the monitors as they were; don't restart the video.
    #[test]
    fn rebuild_only_when_monitors_change_or_explorer_restarted() {
        let s = app_state(true);
        let same = s.monitors.clone();
        assert!(!needs_rebuild(false, &s.monitors, &same));
        assert!(needs_rebuild(true, &s.monitors, &same));
        assert!(needs_rebuild(false, &s.monitors, &same[..1]));
        let mut moved = same.clone();
        moved[1].rect.right = 20;
        assert!(needs_rebuild(false, &s.monitors, &moved));
    }

    // Deferred fix 6: file deleted or USB unplugged while playing.
    #[test]
    fn media_failure_sets_error_when_file_is_gone() {
        let mut s = app_state(true);
        s.settings.wallpaper_path = Some("Z:/definitely/missing.mp4".into());
        assert_eq!(media_failure(&s.settings, false).as_deref(), Some("Wallpaper file not found: Z:/definitely/missing.mp4"));
        assert_eq!(media_failure(&s.settings, true), None, "already reported: no second notification");
    }

    #[test]
    fn media_failure_ignored_when_file_still_there() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.mp4");
        std::fs::write(&path, b"x").unwrap();
        let mut s = app_state(true);
        s.settings.wallpaper_path = Some(path.display().to_string());
        assert_eq!(media_failure(&s.settings, false), None);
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
