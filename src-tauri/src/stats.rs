//! Once a second, read CPU/RAM/network from Windows and send them to the wallpaper pages.

use crate::{state::AppState, wallpapers};
use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub cpu: f32,
    pub ram: f32,
    pub down: f64, // bytes per second
    pub up: f64,
}

fn ft(f: FILETIME) -> u64 {
    (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)
}

fn cpu_times() -> (u64, u64) {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    let _ = unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) };
    (ft(idle), ft(kernel) + ft(user)) // kernel time includes idle time
}

fn ram_percent() -> f32 {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let _ = unsafe { GlobalMemoryStatusEx(&mut m) };
    m.dwMemoryLoad as f32
}

/// Total bytes received/sent on physical (hardware) network adapters.
fn net_bytes() -> (u64, u64) {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    if unsafe { GetIfTable2(&mut table) }.is_err() || table.is_null() {
        return (0, 0);
    }
    let (mut rx, mut tx) = (0, 0);
    unsafe {
        let t = &*table;
        let rows = std::slice::from_raw_parts(t.Table.as_ptr(), t.NumEntries as usize);
        for r in rows {
            // HardwareInterface is bit 0 of InterfaceAndOperStatusFlags; skips loopback/virtual adapters.
            if r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 {
                rx += r.InOctets;
                tx += r.OutOctets;
            }
        }
        FreeMibTable(table as *const _);
    }
    (rx, tx)
}

/// Nobody would see the stats: switched off, or every wallpaper paused.
fn idle(app: &AppHandle) -> bool {
    let state = app.state::<Mutex<AppState>>();
    let s = state.lock().unwrap();
    !s.settings.stats.enabled || s.manual_pause || (!s.paused.is_empty() && s.paused.iter().all(|&p| p))
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let (mut idle0, mut total0) = cpu_times();
        let (mut rx0, mut tx0) = net_bytes();
        let mut t0 = Instant::now();
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let (idle1, total1) = cpu_times();
            let (rx1, tx1) = net_bytes();
            let dt = t0.elapsed().as_secs_f64().max(0.001);
            let busy = (total1 - total0).saturating_sub(idle1 - idle0);
            let stats = Stats {
                cpu: if total1 > total0 { 100.0 * busy as f32 / (total1 - total0) as f32 } else { 0.0 },
                ram: ram_percent(),
                down: rx1.saturating_sub(rx0) as f64 / dt,
                up: tx1.saturating_sub(tx0) as f64 / dt,
            };
            (idle0, total0, rx0, tx0, t0) = (idle1, total1, rx1, tx1, Instant::now());
            if !idle(&app) {
                wallpapers::emit_to_current(&app, "widgets:stats", stats);
            }
        }
    });
}
