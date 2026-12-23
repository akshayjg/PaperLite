/// The parts of Explorer's desktop window tree that decide where a wallpaper window goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DesktopTree {
    pub progman: isize,
    pub defview_parent: Option<isize>,
    pub defview: Option<isize>,
    pub progman_child_workerw: Option<isize>,
    pub workerw_after_defview_host: Option<isize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub parent: isize,
    pub insert_below: Option<isize>,
}

pub fn choose_target(t: &DesktopTree) -> Option<Target> {
    // 24H2+: Progman keeps the icons (SHELLDLL_DefView) and owns a child WorkerW.
    if t.progman_child_workerw.is_some() && t.defview_parent == Some(t.progman) {
        return Some(Target { parent: t.progman, insert_below: t.defview });
    }
    // Classic: icons live in a top-level WorkerW; the next WorkerW draws the wallpaper.
    t.workerw_after_defview_host.map(|w| Target { parent: w, insert_below: None })
}

use crate::geometry::Rect;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, w};

fn hwnd(h: isize) -> HWND {
    HWND(h as _)
}

fn find_child(parent: Option<HWND>, after: Option<HWND>, class: windows::core::PCWSTR) -> Option<HWND> {
    unsafe { FindWindowExW(parent, after, class, None) }.ok().filter(|h| !h.is_invalid())
}

/// Reads Explorer's current desktop window tree (after asking Progman to create its WorkerW).
pub fn read_tree() -> Option<DesktopTree> {
    unsafe {
        let progman = FindWindowW(w!("Progman"), None).ok().filter(|h| !h.is_invalid())?;
        // Undocumented 0x052C makes Progman create the WorkerW used to draw behind the icons.
        let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(0x1), SMTO_NORMAL, 1000, None);

        let mut tree = DesktopTree { progman: progman.0 as isize, ..Default::default() };
        tree.progman_child_workerw = find_child(Some(progman), None, w!("WorkerW")).map(|h| h.0 as isize);

        if let Some(dv) = find_child(Some(progman), None, w!("SHELLDLL_DefView")) {
            tree.defview = Some(dv.0 as isize);
            tree.defview_parent = Some(progman.0 as isize);
        } else {
            // Classic: find the top-level WorkerW that hosts the icons.
            unsafe extern "system" fn cb(top: HWND, data: LPARAM) -> BOOL {
                let tree = unsafe { &mut *(data.0 as *mut DesktopTree) };
                if let Some(dv) = find_child(Some(top), None, w!("SHELLDLL_DefView")) {
                    tree.defview = Some(dv.0 as isize);
                    tree.defview_parent = Some(top.0 as isize);
                    tree.workerw_after_defview_host =
                        find_child(None, Some(top), w!("WorkerW")).map(|h| h.0 as isize);
                    return false.into();
                }
                true.into()
            }
            let _ = EnumWindows(Some(cb), LPARAM(&mut tree as *mut _ as isize));
        }
        Some(tree)
    }
}

/// Puts `child` behind the desktop icons, covering `monitor` (physical px, virtual-screen coords).
pub fn attach(child: isize, monitor: Rect) -> Result<(), String> {
    let tree = read_tree().ok_or("Progman not found")?;
    let target = choose_target(&tree).ok_or_else(|| format!("desktop layout not recognised: {tree:?}"))?;
    let child = hwnd(child);
    let parent = hwnd(target.parent);
    unsafe {
        let style = GetWindowLongPtrW(child, GWL_STYLE) as u32;
        let style = (style & !(WS_POPUP.0 | WS_CAPTION.0 | WS_THICKFRAME.0)) | WS_CHILD.0 | WS_VISIBLE.0;
        SetWindowLongPtrW(child, GWL_STYLE, style as isize);
        let ex = GetWindowLongPtrW(child, GWL_EXSTYLE) as u32 | WS_EX_NOACTIVATE.0;
        SetWindowLongPtrW(child, GWL_EXSTYLE, ex as isize);

        SetParent(child, Some(parent)).map_err(|e| format!("SetParent: {e}"))?;

        let mut pts = [POINT { x: monitor.left, y: monitor.top }, POINT { x: monitor.right, y: monitor.bottom }];
        windows::Win32::Graphics::Gdi::MapWindowPoints(None, Some(parent), &mut pts);
        let after = target.insert_below.map(hwnd).unwrap_or(HWND_TOP);
        SetWindowPos(
            child,
            Some(after),
            pts[0].x,
            pts[0].y,
            pts[1].x - pts[0].x,
            pts[1].y - pts[0].y,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
        )
        .map_err(|e| format!("SetWindowPos: {e}"))?;
    }
    eprintln!("[desktop] attached under {:?} ({target:?})", parent);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGMAN: isize = 10;
    const DEFVIEW: isize = 20;
    const WORKERW: isize = 30;

    #[test]
    fn new_layout_parents_to_progman_below_icons() {
        let t = DesktopTree {
            progman: PROGMAN,
            defview_parent: Some(PROGMAN),
            defview: Some(DEFVIEW),
            progman_child_workerw: Some(WORKERW),
            workerw_after_defview_host: None,
        };
        assert_eq!(
            choose_target(&t),
            Some(Target { parent: PROGMAN, insert_below: Some(DEFVIEW) })
        );
    }

    #[test]
    fn classic_layout_parents_to_sibling_workerw() {
        let t = DesktopTree {
            progman: PROGMAN,
            defview_parent: Some(99),
            defview: Some(DEFVIEW),
            progman_child_workerw: None,
            workerw_after_defview_host: Some(WORKERW),
        };
        assert_eq!(choose_target(&t), Some(Target { parent: WORKERW, insert_below: None }));
    }

    #[test]
    fn unknown_layout_is_none() {
        let t = DesktopTree { progman: PROGMAN, defview_parent: Some(PROGMAN), defview: Some(DEFVIEW), ..Default::default() };
        assert_eq!(choose_target(&t), None);
    }

    #[test]
    fn both_shapes_present_new_layout_wins() {
        let t = DesktopTree {
            progman: PROGMAN,
            defview_parent: Some(PROGMAN),
            defview: Some(DEFVIEW),
            progman_child_workerw: Some(WORKERW),
            workerw_after_defview_host: Some(77),
        };
        assert_eq!(
            choose_target(&t),
            Some(Target { parent: PROGMAN, insert_below: Some(DEFVIEW) })
        );
    }
}
