//! Win32 side of auto-pause: window snapshots, WinEvent hooks and the worker that applies
//! `occlusion::paused_monitors`. All decisions live in occlusion.rs.

use crate::geometry::Rect;
use crate::monitors::Monitor;
use crate::occlusion::{SystemState, WinInfo, paused_monitors};
use crate::{state::AppState, wallpapers};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Manager};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::Shell::{QUERY_USER_NOTIFICATION_STATE, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

static TICK: OnceLock<Mutex<Sender<()>>> = OnceLock::new();

/// Asks the worker to re-check soon (debounced).
pub fn tick() {
    if let Some(tx) = TICK.get() {
        let _ = tx.lock().unwrap().send(());
    }
}

fn to_rect(r: RECT) -> Rect {
    Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
}

fn class_name(h: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

const SHELL_CLASSES: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

/// Every top-level window, described for `paused_monitors`.
pub fn snapshot(monitors: &[Monitor]) -> Vec<WinInfo> {
    struct Ctx<'a> {
        monitors: &'a [Monitor],
        out: Vec<WinInfo>,
        pid: u32,
    }
    unsafe extern "system" fn cb(h: HWND, data: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(data.0 as *mut Ctx) };
        unsafe {
            let mut rect = RECT::default();
            let _ = GetWindowRect(h, &mut rect);
            let mut cloaked: u32 = 0;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let monitor = {
                let hm = MonitorFromWindow(h, MONITOR_DEFAULTTONULL);
                let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                if !hm.is_invalid() && GetMonitorInfoW(hm, &mut mi).as_bool() {
                    let r = to_rect(mi.rcMonitor);
                    ctx.monitors.iter().position(|m| m.rect == r)
                } else {
                    None
                }
            };
            ctx.out.push(WinInfo {
                rect: to_rect(rect),
                monitor,
                maximized: IsZoomed(h).as_bool(),
                visible: IsWindowVisible(h).as_bool(),
                minimized: IsIconic(h).as_bool(),
                cloaked: cloaked != 0,
                tool_window: ex & WS_EX_TOOLWINDOW.0 != 0,
                click_through: ex & WS_EX_TRANSPARENT.0 != 0,
                ignored: pid == ctx.pid || SHELL_CLASSES.contains(&class_name(h).as_str()),
            });
        }
        true.into()
    }
    let mut ctx = Ctx { monitors, out: Vec::new(), pid: std::process::id() };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.out
}

/// Only exclusive-mode D3D and presentation mode pause every monitor. QUNS_BUSY is ignored:
/// any always-on-top full-screen window (even a click-through overlay) makes Windows report it,
/// which would pause forever. Borderless full-screen apps are caught per monitor by the rect rule.
fn pauses_everything(s: QUERY_USER_NOTIFICATION_STATE) -> bool {
    s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE
}

/// An exclusive full-screen game or presentation mode (reported system-wide).
pub fn fullscreen_app() -> bool {
    unsafe { SHQueryUserNotificationState() }.is_ok_and(pauses_everything)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Shell::{QUNS_ACCEPTS_NOTIFICATIONS, QUNS_BUSY, QUNS_NOT_PRESENT};

    #[test]
    fn exclusive_fullscreen_and_presentation_pause_everything() {
        assert!(pauses_everything(QUNS_RUNNING_D3D_FULL_SCREEN));
        assert!(pauses_everything(QUNS_PRESENTATION_MODE));
    }

    // Review Focus 2: an always-on-top click-through overlay makes Windows report BUSY forever.
    #[test]
    fn busy_does_not_pause_everything() {
        assert!(!pauses_everything(QUNS_BUSY));
        assert!(!pauses_everything(QUNS_ACCEPTS_NOTIFICATIONS));
        assert!(!pauses_everything(QUNS_NOT_PRESENT));
    }
}

fn recompute(app: &AppHandle) {
    let state = app.state::<Mutex<AppState>>();
    let (monitors, sys) = {
        let s = state.lock().unwrap();
        (s.monitors.clone(), s.sys)
    };
    if monitors.is_empty() {
        return;
    }
    let rects: Vec<Rect> = monitors.iter().map(|m| m.rect).collect();
    let sys = SystemState { fullscreen_app: fullscreen_app(), ..sys };
    let paused = paused_monitors(&rects, &snapshot(&monitors), sys);
    let changed = {
        let mut s = state.lock().unwrap();
        let changed = s.paused != paused;
        s.paused = paused.clone();
        changed
    };
    if changed {
        eprintln!("[occlusion] paused={paused:?} {sys:?}");
        wallpapers::broadcast(app);
    }
}

unsafe extern "system" fn on_win_event(_: HWINEVENTHOOK, event: u32, h: HWND, id_object: i32, _: i32, _: u32, _: u32) {
    // LOCATIONCHANGE also fires for carets and cursors; only top-level windows matter.
    if event == EVENT_OBJECT_LOCATIONCHANGE && (id_object != OBJID_WINDOW.0 || unsafe { GetAncestor(h, GA_ROOT) } != h) {
        return;
    }
    tick();
}

/// Starts the hook thread and the worker (debounce 150 ms, 1 s safety poll).
pub fn start(app: AppHandle) {
    let (tx, rx) = mpsc::channel::<()>();
    if TICK.set(Mutex::new(tx)).is_err() {
        return;
    }
    std::thread::spawn(|| unsafe {
        let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        for (min, max) in [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
        ] {
            SetWinEventHook(min, max, None, Some(on_win_event), 0, 0, flags);
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
    std::thread::spawn(move || loop {
        match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(()) => {
                std::thread::sleep(Duration::from_millis(150));
                while rx.try_recv().is_ok() {}
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        recompute(&app);
    });
}
