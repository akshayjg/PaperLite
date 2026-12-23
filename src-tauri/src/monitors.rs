use crate::geometry::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Monitor {
    pub rect: Rect,
    pub primary: bool,
}

/// All monitors in physical pixels, virtual-screen coordinates, sorted by `sort_monitors`.
pub fn list() -> Vec<Monitor> {
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
    use windows::core::BOOL;

    unsafe extern "system" fn cb(h: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let out = unsafe { &mut *(data.0 as *mut Vec<Monitor>) };
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if unsafe { GetMonitorInfoW(h, &mut mi) }.as_bool() {
            let r = mi.rcMonitor;
            out.push(Monitor {
                rect: Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom },
                primary: mi.dwFlags & 1 != 0, // MONITORINFOF_PRIMARY
            });
        }
        true.into()
    }

    let mut out: Vec<Monitor> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut out as *mut _ as isize));
    }
    sort_monitors(out)
}

/// Stable order: primary first, then left-to-right, top-to-bottom. Index i ↔ window `wallpaper-{i}`.
pub fn sort_monitors(mut v: Vec<Monitor>) -> Vec<Monitor> {
    v.sort_by_key(|m| (!m.primary, m.rect.left, m.rect.top));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(left: i32, primary: bool) -> Monitor {
        Monitor { rect: Rect { left, top: 0, right: left + 1920, bottom: 1080 }, primary }
    }

    #[test]
    fn primary_first_then_left_to_right() {
        let sorted = sort_monitors(vec![m(1920, false), m(-1920, false), m(0, true)]);
        assert_eq!(sorted, vec![m(0, true), m(-1920, false), m(1920, false)]);
    }
}
