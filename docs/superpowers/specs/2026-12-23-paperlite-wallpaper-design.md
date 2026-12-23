# PaperLite v1 — Live Wallpaper: Design

Date: 2026-12-23
Status: reviewed, awaiting owner approval

## Intent

PaperLite is a Windows live-wallpaper app, released publicly with an installer. It is inspired by
[Lite Wallpaper](https://github.com/HM-dev3/lite-wallpaper) but written from scratch: no code is
copied (that repo has no license file). The long-term roadmap is **wallpaper → widgets → themes**,
and the app's distinct look comes in the themes phase. This document covers **v1: the wallpaper only**.

The stack is chosen with the later phases in mind: widgets and themes are where the owner wants
to spend creative effort, so they should be cheap to build. That is why the UI is web tech.

## Goals (v1)

- Set a **video (MP4, WebM), animated GIF, or static image** (PNG, JPG, WebP) as the desktop
  wallpaper, rendered **behind the desktop icons**.
- Pick the file with a file picker or drag-and-drop in the settings window.
- Scaling mode: **Fill** (cover and crop, default), **Fit** (contain), **Stretch**.
- Video is **muted** by default (mute toggle in settings).
- **Auto-pause** when the desktop isn't visible on a monitor: when a full-screen app is active, or
  a maximized window covers that monitor. Also pause when the session is locked or the display
  is off. Resume when the desktop is visible again. Pausing is **per monitor**.
- **Multi-monitor:** the same wallpaper on every monitor, one wallpaper window per monitor.
  React to monitors being added, removed, or rearranged, and to DPI changes.
- **Tray icon** with Pause/Resume, Open settings, Quit.
- **Start with Windows** toggle (off by default).
- Persist the chosen wallpaper and settings, and restore them on launch.
- **Single instance:** launching again opens the settings window of the running instance.
- **Release:** per-user NSIS installer (no admin), **auto-updates**, and a GitHub Actions release
  pipeline that builds on a version tag.

## Non-goals (v1, planned later)

Playlists and crossfades; web-page (HTML) wallpapers (likely the first addition); a different
wallpaper per monitor or spanning one wallpaper across monitors; widgets; themes and the visual
design of the settings window; pausing on battery; audio-reactive anything; Linux/macOS;
code-signing certificate.

## Anti-goals (my proposals: it would be a failure if…)

- …it makes games or full-screen video stutter. When paused it should use close to 0% CPU and GPU.
- …quitting or a crash leaves the desktop **black or frozen** on a stale frame. Quit must restore
  the normal Windows wallpaper.
- …installing or running it needs **admin rights**.
- …it breaks when Explorer restarts. It must re-attach.

## Constraints

- Windows 10 (1809+) and Windows 11, x64. **Windows 11 24H2 changed the desktop window tree**, so
  attaching behind the icons must handle both the classic layout and the 24H2+ layout.
- WebView2 runtime: built into Windows 11. On Windows 10 the installer uses the WebView2
  bootstrapper (Tauri `webviewInstallMode: downloadBootstrapper`).
- Video formats are limited to what WebView2 (Chromium) plays: H.264/MP4, VP8/VP9/AV1 WebM.
  HEVC works only if the PC has the Microsoft HEVC extension. Unsupported files show a clear error
  in settings and are never applied.
- Release binaries are **unsigned** in v1, so Windows SmartScreen will warn "unknown publisher".
  This is documented in the README/release notes. Signing can be added later in CI with no
  change to the app.

## Approaches considered

| | A. Tauri (Rust + web UI) | B. C#/.NET (WinUI/WPF) | C. Pure Rust + Direct3D |
|---|---|---|---|
| RAM while playing | ~100–150 MB | ~80–150 MB (with libmpv) | ~30–50 MB |
| Installer size | ~5–10 MB | ~40–80 MB | ~3–5 MB |
| Wallpaper effort | Medium | Medium | High |
| Widgets/themes effort | Low (HTML/CSS) | Medium (XAML) | High (hand-drawn Direct2D) |
| Freedom to design your own look | Highest | Medium | High, but slow to get there |

**Picked: A (Tauri)** by the owner. Widgets and themes are cheapest in HTML/CSS, which is where
the owner wants to spend effort. The memory cost matters little because playback pauses when the
desktop is hidden. If playback efficiency becomes a problem, video rendering alone can later move
to native code behind the same interface. B was rejected because its built-in video player is weak
and XAML theming is heavier than CSS. C was rejected because the widget and theme phases would cost
far too much.

## Design

### Stack (decided)

- **Tauri v2**, Rust stable, `windows` crate for Win32.
- Frontend: **vanilla TypeScript + Vite** (the Tauri template). No UI framework in v1, and the
  question gets revisited in the widgets phase. *(my call)*
- Plugins: `tray-icon` (core feature), `tauri-plugin-autostart`, `tauri-plugin-store`,
  `tauri-plugin-single-instance`, `tauri-plugin-dialog`, `tauri-plugin-updater`.

### Windows

1. **Wallpaper windows**: one per monitor. Borderless, no taskbar entry, not focusable,
   click-through. Each one is sized to the monitor's physical-pixel rect. Each loads
   `wallpaper.html`.
2. **Settings window**: an ordinary window, hidden at startup, opened from the tray or by a second
   launch. Plain styling in v1.

### Attaching behind the icons (Rust, `desktop` module)

- **Classic layout (pre-24H2):** send `0x052C` to `Progman` to spawn the `WorkerW`, find the
  `WorkerW` that follows the one holding `SHELLDLL_DefView`, and `SetParent` the wallpaper window
  into it.
- **24H2+ layout:** `Progman` owns `SHELLDLL_DefView` and a child `WorkerW`. Parent the
  wallpaper window to `Progman` and z-order it just below `SHELLDLL_DefView`.
- Detect which layout exists at runtime by inspecting the window tree, not by checking the OS
  version.
- Window positions are in **Progman/WorkerW client coordinates** (the virtual-screen origin can
  be negative with multiple monitors).
- **Re-attach** on the `TaskbarCreated` registered message (Explorer restart). Re-layout on
  `WM_DISPLAYCHANGE` and `WM_DPICHANGED`.
- **Detach/restore on quit:** destroy the wallpaper windows, then force the desktop to repaint
  without changing the user's wallpaper setting, so Slideshow, Spotlight and solid colors are not
  disturbed. Re-apply `SPI_GETDESKWALLPAPER` → `SPI_SETDESKWALLPAPER` only as a fallback, and only
  when the background is a single fixed image. Also do this best-effort in a panic hook.
  *(my call, from the review)*

### Rendering (`wallpaper.html`)

- Video: `<video autoplay loop muted playsinline>`. GIF and images: `<img>`.
- Scaling via CSS `object-fit`: `cover` / `contain` / `fill`.
- Local files are served through Tauri's asset protocol (`convertFileSrc`). The picked file's path
  is added to the asset scope at runtime. If the file is missing at launch, show the plain
  Windows wallpaper (hide our windows) and report it in settings.
- The page listens for `pause` / `play` / `set-wallpaper` / `set-settings` events from Rust.
- When unmuted, only the **primary monitor's** window plays sound. Other windows stay muted, so
  audio doesn't play out of sync once per monitor. *(my call)*
- An `<img>` GIF can't be paused, so pausing a GIF **hides** it. *(my call)*

### Auto-pause (Rust, `occlusion` module)

- Triggers: `SetWinEventHook` for `EVENT_SYSTEM_FOREGROUND`, `EVENT_OBJECT_LOCATIONCHANGE`
  (top-level windows only), and minimize/restore. Debounce them, and back them with a 1-second poll
  as a safety net.
- Decision per monitor: **paused** if any visible, non-cloaked, non-tool top-level window on that
  monitor is maximized or covers the whole monitor rect, *or* if `SHQueryUserNotificationState`
  reports full-screen D3D, presentation mode, or busy. Ignore our own windows, the desktop
  windows, and the taskbar. `SHQueryUserNotificationState` reports for the whole system, not per
  monitor, so a full-screen D3D app pauses **every** monitor. This matches the "no game stutter"
  goal. *(my call)*
- Also pause all monitors on session lock and display-off (`WTSRegisterSessionNotification`,
  `RegisterPowerSettingNotification` with `GUID_CONSOLE_DISPLAY_STATE`).
- A manual Pause from the tray overrides auto-resume until the user chooses Resume.
- The decision logic is a **pure function** (monitor rects + window snapshots → set of paused
  monitors) with unit tests. The Win32 snapshot code stays thin.

### Settings and persistence

`tauri-plugin-store` JSON in the app data dir:
`{ wallpaperPath, kind: "video"|"image", fit: "cover"|"contain"|"fill", muted, autostart }`.
Changes apply live.

### Release

- Tauri NSIS bundler, `installMode: currentUser`.
- Auto-update: `tauri-plugin-updater` with a Tauri updater keypair. The private key and its
  password are stored only as GitHub Actions secrets. The endpoint is the `latest.json` asset on
  GitHub Releases. Check on launch and then every 24 h, and install with user confirmation.
- CI: GitHub Actions with `tauri-action` on `v*` tags. It builds, signs the update artifacts,
  and creates a draft release.

### Success criteria

- Video plays behind the icons on Win10 22H2 and Win11 23H2/24H2, single and dual monitor.
- Opening a full-screen game or video, or maximizing a window, pauses within ~0.5 s. The
  paused state shows ~0% CPU/GPU for our processes in Task Manager.
- Killing `explorer.exe` and restarting it re-attaches the wallpaper.
- Quit (and a forced kill followed by Explorer refresh) leaves the normal Windows wallpaper.
- A fresh install with no admin works, and an update from version N to N+1 works via the updater.

## Left to the builder

Project layout and module boundaries beyond those named above; debounce timings; exact event
names; the settings UI layout (plain); the tray icon artwork (placeholder for v1); test harness
details; how to verify the 24H2 layout (a VM or a real machine).

## Identity and hosting (decided, permanent after first release)

- Source and releases: **public** repo `github.com/akshayjg/PaperLite`.
- Updater endpoint:
  `https://github.com/akshayjg/PaperLite/releases/latest/download/latest.json`.
- Bundle identifier: **`com.akshayjg.paperlite`**.
- Publisher name in the installer: **akshayjg**.
- Manual step only the owner can do: generate the Tauri updater keypair
  (`tauri signer generate`), and add the private key and password as GitHub Actions secrets.

## Open for the owner (not blocking v1)

- The project's license.
