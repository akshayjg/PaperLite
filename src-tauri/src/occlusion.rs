//! Decides which monitors should pause. Pure logic; the Win32 snapshot lives in occlusion_win.rs.

use crate::geometry::Rect;

/// One top-level window as seen by the snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WinInfo {
    pub rect: Rect,
    /// Index into the monitor list (MonitorFromWindow), if known.
    pub monitor: Option<usize>,
    pub maximized: bool,
    pub visible: bool,
    pub minimized: bool,
    pub cloaked: bool,
    pub tool_window: bool,
    /// WS_EX_TRANSPARENT: overlays (Discord, NVIDIA, Game Bar) that cover the screen but show it.
    pub click_through: bool,
    /// Shell windows and our own.
    pub ignored: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SystemState {
    pub fullscreen_app: bool,
    pub locked: bool,
    pub display_off: bool,
}

/// `result[i]` is true when monitor `i`'s desktop is hidden, so its wallpaper should pause.
pub fn paused_monitors(monitors: &[Rect], windows: &[WinInfo], sys: SystemState) -> Vec<bool> {
    if sys.fullscreen_app || sys.locked || sys.display_off {
        return vec![true; monitors.len()];
    }
    let blockers: Vec<&WinInfo> = windows
        .iter()
        .filter(|w| w.visible && !w.minimized && !w.cloaked && !w.tool_window && !w.click_through && !w.ignored)
        .collect();
    monitors
        .iter()
        .enumerate()
        .map(|(i, m)| blockers.iter().any(|w| (w.maximized && w.monitor == Some(i)) || w.rect.contains(m)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    const B: Rect = Rect { left: -1920, top: 0, right: 0, bottom: 1080 };
    const MONS: [Rect; 2] = [A, B];

    fn win(left: i32, top: i32, right: i32, bottom: i32) -> WinInfo {
        WinInfo { rect: Rect { left, top, right, bottom }, visible: true, ..Default::default() }
    }

    fn run(windows: &[WinInfo]) -> Vec<bool> {
        paused_monitors(&MONS, windows, SystemState::default())
    }

    #[test]
    fn no_windows_nothing_paused() {
        assert_eq!(run(&[]), vec![false, false]);
    }

    #[test]
    fn maximized_on_b_pauses_only_b() {
        let w = WinInfo { maximized: true, monitor: Some(1), ..win(-1928, -8, 8, 1048) };
        assert_eq!(run(&[w]), vec![false, true]);
    }

    #[test]
    fn borderless_fullscreen_on_a_pauses_a() {
        assert_eq!(run(&[win(0, 0, 1920, 1080)]), vec![true, false]);
    }

    #[test]
    fn slightly_smaller_window_does_not_pause() {
        assert_eq!(run(&[win(0, 0, 1919, 1080)]), vec![false, false]);
    }

    #[test]
    fn window_spanning_both_pauses_both() {
        assert_eq!(run(&[win(-1920, 0, 1920, 1080)]), vec![true, true]);
    }

    #[test]
    fn minimized_maximized_window_ignored() {
        let w = WinInfo { maximized: true, minimized: true, monitor: Some(0), ..win(-8, -8, 1928, 1048) };
        assert_eq!(run(&[w]), vec![false, false]);
    }

    #[test]
    fn invisible_window_ignored() {
        assert_eq!(run(&[WinInfo { visible: false, ..win(0, 0, 1920, 1080) }]), vec![false, false]);
    }

    #[test]
    fn cloaked_window_ignored() {
        assert_eq!(run(&[WinInfo { cloaked: true, ..win(0, 0, 1920, 1080) }]), vec![false, false]);
    }

    #[test]
    fn tool_window_ignored() {
        assert_eq!(run(&[WinInfo { tool_window: true, ..win(0, 0, 1920, 1080) }]), vec![false, false]);
    }

    // Review Focus 2
    #[test]
    fn click_through_fullscreen_overlay_ignored() {
        assert_eq!(run(&[WinInfo { click_through: true, ..win(0, 0, 1920, 1080) }]), vec![false, false]);
    }

    #[test]
    fn own_or_shell_window_ignored() {
        assert_eq!(run(&[WinInfo { ignored: true, ..win(0, 0, 1920, 1080) }]), vec![false, false]);
    }

    #[test]
    fn fullscreen_app_pauses_all() {
        let sys = SystemState { fullscreen_app: true, ..Default::default() };
        assert_eq!(paused_monitors(&MONS, &[], sys), vec![true, true]);
    }

    #[test]
    fn locked_pauses_all() {
        let sys = SystemState { locked: true, ..Default::default() };
        assert_eq!(paused_monitors(&MONS, &[], sys), vec![true, true]);
    }

    #[test]
    fn display_off_pauses_all() {
        let sys = SystemState { display_off: true, ..Default::default() };
        assert_eq!(paused_monitors(&MONS, &[], sys), vec![true, true]);
    }
}
