//! Hidden top-level window on its own thread that turns Windows broadcasts into `SysEvent`s.
//! (A message-only window would not receive broadcasts like TaskbarCreated or WM_DISPLAYCHANGE.)

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{POWERBROADCAST_SETTING, RegisterPowerSettingNotification};
use windows::Win32::System::RemoteDesktop::{NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification};
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysEvent {
    ExplorerRestarted,
    DisplayChanged,
    Locked(bool),
    DisplayOn(bool),
    Resumed,
}

type Handler = Box<dyn Fn(SysEvent) + Send + Sync>;
static HANDLER: OnceLock<Handler> = OnceLock::new();
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

const WTS_SESSION_LOCK: usize = 0x7;
const WTS_SESSION_UNLOCK: usize = 0x8;
const PBT_APMRESUMEAUTOMATIC: usize = 0x12;
const PBT_POWERSETTINGCHANGE: usize = 0x8013;

fn emit(e: SysEvent) {
    if let Some(h) = HANDLER.get() {
        h(e);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let taskbar_created = TASKBAR_CREATED.load(Ordering::Relaxed);
    match msg {
        m if m != 0 && m == taskbar_created => emit(SysEvent::ExplorerRestarted),
        WM_DISPLAYCHANGE | WM_DPICHANGED => emit(SysEvent::DisplayChanged),
        WM_SETTINGCHANGE if wp.0 == SPI_SETWORKAREA.0 as usize => emit(SysEvent::DisplayChanged),
        WM_WTSSESSION_CHANGE => match wp.0 {
            WTS_SESSION_LOCK => emit(SysEvent::Locked(true)),
            WTS_SESSION_UNLOCK => emit(SysEvent::Locked(false)),
            _ => {}
        },
        WM_POWERBROADCAST => match wp.0 {
            PBT_APMRESUMEAUTOMATIC => emit(SysEvent::Resumed),
            PBT_POWERSETTINGCHANGE => {
                let s = unsafe { &*(lp.0 as *const POWERBROADCAST_SETTING) };
                if s.PowerSetting == GUID_CONSOLE_DISPLAY_STATE {
                    // Data: 0 = off, 1 = on, 2 = dimmed (still visible).
                    emit(SysEvent::DisplayOn(s.Data[0] != 0));
                }
            }
            _ => {}
        },
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

/// Starts the listener thread. Call once; `on_event` runs on that thread.
pub fn start(on_event: impl Fn(SysEvent) + Send + Sync + 'static) {
    if HANDLER.set(Box::new(on_event)).is_err() {
        return;
    }
    std::thread::spawn(|| unsafe {
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = w!("PaperLiteSysEvents");
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: module.into(), lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        let hwnd = match CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("PaperLite events"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module.into()),
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                eprintln!("[sysevents] window: {e}");
                return;
            }
        };
        let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        let _ = RegisterPowerSettingNotification(HANDLE(hwnd.0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}
