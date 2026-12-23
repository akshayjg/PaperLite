# PaperLite v1 — Live Wallpaper Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a Windows app that shows a video, GIF or image behind the desktop icons. It pauses
itself when the desktop is hidden, lives in the tray, and ships as a per-user installer that
updates itself.

**Architecture:** Tauri v2. Rust owns everything Windows-specific: one borderless WebView window
per monitor, attached behind the icons (with both the classic and the 24H2+ desktop layout
handled); a hidden system-events window (Explorer restart, display change, lock, display power,
resume); occlusion detection, which decides which monitors pause; the tray; settings; and updates.
Plain TypeScript pages render the media (`wallpaper.html`) and the settings window (`index.html`).
Rust pushes one full `WallpaperState` to each wallpaper window whenever anything changes.

**Tech Stack:** Tauri 2, Rust stable, `windows` crate, Vite + vanilla TypeScript, Vitest + jsdom,
tauri-plugin-{single-instance, autostart, store, dialog, updater}, GitHub Actions +
`tauri-apps/tauri-action`.

**Spec:** `docs/superpowers/specs/2026-12-23-paperlite-wallpaper-design.md`. Read it before
starting any task.

## Global Constraints

- Windows 10 (1809+) and Windows 11, x64. The dev machine is Windows 11 build 26300, which has the **new (24H2+) desktop layout**. The classic layout must be verified on a Windows 10 22H2 or Windows 11 23H2 VM.
- Product name `PaperLite`. Bundle identifier `com.akshayjg.paperlite`. Publisher `akshayjg`. Public repo `github.com/akshayjg/PaperLite`. These are permanent after the first release.
- Updater endpoint: `https://github.com/akshayjg/PaperLite/releases/latest/download/latest.json`.
- Supported files: video `mp4`, `m4v`, `webm`; image `png`, `jpg`, `jpeg`, `webp`, `gif` (case-insensitive). Anything else is rejected and never applied.
- Scaling values: `cover` (labelled "Fill", default), `contain` ("Fit"), `fill` ("Stretch").
- Video is muted by default. When unmuted, only the **primary** monitor plays sound.
- Never require admin rights: NSIS `installMode: currentUser`.
- Quitting must never leave the desktop black or frozen, and must never change the user's Windows wallpaper setting except to re-apply the same fixed picture.
- No code copied from github.com/HM-dev3/lite-wallpaper.
- The `windows` crate version may differ from Tauri's. Convert handles via the raw pointer (`HWND(tauri_hwnd.0 as _)`) and never pass Tauri's `HWND` type directly.
- Version single source: `package.json` `version`. `tauri.conf.json` uses `"version": "../package.json"`.

## Review Focus

1. **The wallpaper file is missing at launch** (deleted, moved, or on an unplugged USB drive). The plain Windows wallpaper should show, settings should say which file is missing, and nothing should crash. → test in Task 2 (`resolve` → `NotFound`).
2. **Invisible full-screen overlay windows are open** (Discord, NVIDIA or Steam overlays, screen-recorder frames: click-through, full-monitor size). The wallpaper must not stay paused forever. → test in Task 7 (`click_through` windows ignored).
3. **The file path contains spaces, `#`, `%` or non-English letters** (`D:\Vids\my #1 100% ü.mp4`). It should play normally. → Rust test in Task 2, manual check in Task 5.
4. **Monitors change while running** (plugged in, unplugged, resolution or scaling changed). Exactly one window per monitor at the new size, with no gaps and no leftover windows. → manual check in Task 4.
5. **Sleep/resume and lock/unlock.** The video plays again afterwards instead of staying frozen. → manual check in Task 8.

---

## File Map

```
package.json, vite.config.ts, tsconfig.json, vitest.config.ts
index.html                      settings window
wallpaper.html                  wallpaper page (one per monitor)
src/types.ts                    Kind, Fit, Settings, AppStatus, WallpaperState (mirror Rust)
src/media.ts                    applyState() — builds/updates <video>/<img>; pure DOM, tested
src/media.test.ts
src/wallpaper.ts                wallpaper page entry: init + event listener
src/probe.ts                    probeMedia() — checks the WebView can actually decode a file
src/settings.ts                 settings window entry
src/settings.css                plain styles
src-tauri/Cargo.toml, build.rs, tauri.conf.json
src-tauri/capabilities/main.json, wallpaper.json
src-tauri/src/main.rs           calls paperlite_lib::run()
src-tauri/src/lib.rs            builder, plugins, setup, run-event handler
src-tauri/src/geometry.rs       Rect
src-tauri/src/settings.rs       Kind, Fit, Settings, WallpaperError, kind_for_path, resolve, load, save
src-tauri/src/state.rs          AppState (behind Mutex)
src-tauri/src/monitors.rs       Monitor, list(), sort_monitors()
src-tauri/src/desktop.rs        DesktopTree, Target, choose_target, attach, refresh_desktop, should_reapply_wallpaper
src-tauri/src/sysevents.rs      SysEvent, start()
src-tauri/src/wallpapers.rs     WallpaperState, state_for, rebuild, refresh, broadcast, destroy_all
src-tauri/src/occlusion.rs      WinInfo, SystemState, paused_monitors (pure)
src-tauri/src/occlusion_win.rs  snapshot, WinEvent hooks, worker thread
src-tauri/src/commands.rs       Tauri commands
src-tauri/src/tray.rs           tray icon + menu
src-tauri/src/updater.rs        launch + 24h update check
.github/workflows/ci.yml, release.yml
README.md
```

---

### Task 1: Scaffold, git, CI

**Files:**
- Create: everything under the scaffold, plus `vitest.config.ts`, `wallpaper.html`, `src/wallpaper.ts`, `.github/workflows/ci.yml`
- Modify: `vite.config.ts`, `package.json`, `src-tauri/tauri.conf.json`

**Interfaces:**
- Produces: the Rust lib crate `paperlite_lib` with `pub fn run()`; two Vite entry pages, `index.html` and `wallpaper.html`; `npm test` running Vitest.

- [ ] **Step 1:** `git init -b main` in the project root. Keep the existing `docs/`.
- [ ] **Step 2:** Scaffold: `npm create tauri-app@latest . -- --template vanilla-ts --manager npm --identifier com.akshayjg.paperlite -y`. If it refuses the non-empty folder, scaffold into a temp folder and move the files in.
- [ ] **Step 3:** In `tauri.conf.json`, set `productName: "PaperLite"`, `version: "../package.json"`, and `identifier: "com.akshayjg.paperlite"`. Set the main window to `label: "main"`, `title: "PaperLite"`, `width: 720`, `height: 560`. Set the `package.json` version to `0.1.0`. Set the Rust lib name to `paperlite_lib`.
- [ ] **Step 4:** Make Vite multi-page: `build.rollupOptions.input = { main: "index.html", wallpaper: "wallpaper.html" }`. Create `wallpaper.html` with `<body style="margin:0;background:#000;overflow:hidden"><div id="root" style="position:fixed;inset:0"></div><script type="module" src="/src/wallpaper.ts"></script></body>`. Leave `src/wallpaper.ts` empty for now.
- [ ] **Step 5:** `npm i -D vitest jsdom`, then create `vitest.config.ts` with `test.environment = "jsdom"` and set `"test": "vitest run --passWithNoTests"`.
- [ ] **Step 6:** Create `.github/workflows/ci.yml`. It runs on push and pull_request, on `windows-latest`: `npm ci`, `npm test`, `npm run build`, and `cargo test --manifest-path src-tauri/Cargo.toml`. Use `dtolnay/rust-toolchain@stable` and `Swatinem/rust-cache@v2` with `workspaces: src-tauri`.
- [ ] **Step 7: Verify.** `npm run tauri dev` opens a window titled "PaperLite". `npm test` exits 0. `cargo test --manifest-path src-tauri/Cargo.toml` exits 0.
- [ ] **Step 8: Commit.** `git add -A && git commit -m "chore: scaffold Tauri app with CI"`

---

### Task 2: Settings model and file validation

**Files:**
- Create: `src-tauri/src/geometry.rs`, `src-tauri/src/settings.rs`, `src-tauri/src/state.rs`
- Modify: `src-tauri/src/lib.rs` (mods, register `tauri-plugin-store`), `src-tauri/Cargo.toml` (`tauri-plugin-store`, `serde`, `serde_json`; dev: `tempfile`)

**Interfaces:**
- Produces:
  - `geometry::Rect { left: i32, top: i32, right: i32, bottom: i32 }` (Copy, Debug, PartialEq, Serialize) with `fn contains(&self, other: &Rect) -> bool`.
  - `settings::Kind { Video, Image }`. Serde lowercase: `"video"`, `"image"`.
  - `settings::Fit { Cover, Contain, Fill }`. Serde lowercase. `Default = Cover`.
  - `settings::Settings { wallpaper_path: Option<String>, kind: Option<Kind>, fit: Fit, muted: bool }`. Serde camelCase, `#[serde(default)]`, `Default` has `muted: true`.
  - `settings::WallpaperError { NotFound(String /*path*/), Unsupported(String /*ext*/) }`, which implements `Display`. NotFound → `"Wallpaper file not found: {path}"`. Unsupported → `"PaperLite can't use .{ext} files. Use MP4, WebM, GIF, PNG, JPG or WebP."`
  - `settings::kind_for_path(path: &Path) -> Result<Kind, WallpaperError>`. It checks existence first, then the extension (case-insensitive) against the Global Constraints list.
  - `settings::resolve(s: &Settings) -> Result<Option<Kind>, WallpaperError>`. With no path → `Ok(None)`. Otherwise → `kind_for_path`.
  - `settings::load(app: &AppHandle) -> Settings` (store file `settings.json`, key `"settings"`; a missing or corrupt value gives `Settings::default()`), and `settings::save(app: &AppHandle, s: &Settings) -> Result<(), String>`.
  - `state::AppState { settings: Settings, error: Option<String>, monitors: Vec<Monitor>, manual_pause: bool, paused: Vec<bool> }` with `Default`, managed as `Mutex<AppState>`. Task 3 defines `Monitor`. In this task, add `monitors.rs` with only the `Monitor` struct (`rect: Rect, primary: bool`).

- [ ] **Step 1: Write the failing tests** in `settings.rs` `#[cfg(test)]`. Use `tempfile::tempdir()` and create real files:

```rust
#[test] fn upper_case_mp4_is_video()      { assert_eq!(kind_for_path(&touch("a.MP4")), Ok(Kind::Video)); }
#[test] fn webm_m4v_are_video()           { for n in ["a.webm","a.m4v"] { assert_eq!(kind_for_path(&touch(n)), Ok(Kind::Video)); } }
#[test] fn gif_png_jpg_jpeg_webp_image()  { for n in ["a.gif","a.png","a.jpg","a.jpeg","a.webp"] { assert_eq!(kind_for_path(&touch(n)), Ok(Kind::Image)); } }
#[test] fn mkv_is_unsupported()           { assert_eq!(kind_for_path(&touch("a.mkv")), Err(WallpaperError::Unsupported("mkv".into()))); }
#[test] fn no_extension_is_unsupported()  { assert_eq!(kind_for_path(&touch("noext")), Err(WallpaperError::Unsupported("".into()))); }
#[test] fn missing_file_is_not_found()    { assert!(matches!(kind_for_path(Path::new("Z:/nope/x.mp4")), Err(WallpaperError::NotFound(_)))); }
#[test] fn odd_characters_in_path_ok()    { assert_eq!(kind_for_path(&touch("my #1 100% ü.mp4")), Ok(Kind::Video)); }   // Review Focus 3
#[test] fn resolve_without_path_is_none() { assert_eq!(resolve(&Settings::default()), Ok(None)); }
#[test] fn resolve_missing_is_not_found() {                                                                  // Review Focus 1
    let s = Settings { wallpaper_path: Some("Z:/gone.mp4".into()), kind: Some(Kind::Video), ..Default::default() };
    assert!(matches!(resolve(&s), Err(WallpaperError::NotFound(_))));
}
#[test] fn default_settings_json() {
    assert_eq!(serde_json::to_value(Settings::default()).unwrap(),
               serde_json::json!({"wallpaperPath":null,"kind":null,"fit":"cover","muted":true}));
}
#[test] fn empty_json_gives_defaults() { assert_eq!(serde_json::from_str::<Settings>("{}").unwrap(), Settings::default()); }
```

Also in `geometry.rs`: `contains` returns true for an equal rect, true for a larger rect, and false when the inner rect sticks out by 1 px on any side.

- [ ] **Step 2: Run** `cargo test --manifest-path src-tauri/Cargo.toml`. Expected: compile errors or failures.
- [ ] **Step 3: Implement** the Interfaces above. In `lib.rs` setup: register the store plugin, `load` the settings, run `resolve`, put any error's `to_string()` into `AppState.error`, then `app.manage(Mutex::new(state))`.
- [ ] **Step 4: Run** the same command. Expected: all pass.
- [ ] **Step 5: Commit.** `git commit -am "feat: settings model and wallpaper file validation"` (with `git add` for the new files).

---

### Task 3: Attach a window behind the desktop icons

This is the riskiest task. Do it early, and check it on this machine (new layout) before going on.

**Files:**
- Create: `src-tauri/src/desktop.rs`, `src-tauri/src/wallpapers.rs`
- Modify: `src-tauri/src/monitors.rs`, `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml` (`windows` with features `Win32_Foundation`, `Win32_UI_WindowsAndMessaging`, `Win32_Graphics_Gdi`, `Win32_Graphics_Dwm`, `Win32_UI_Shell`, `Win32_UI_Accessibility`, `Win32_System_RemoteDesktop`, `Win32_System_Power`, `Win32_System_Registry`, `Win32_System_LibraryLoader`, `Win32_System_Threading`), `src/wallpaper.ts` (temporary test page)

**Interfaces:**
- Consumes: `Rect`, `Monitor`, `AppState`.
- Produces:
  - `monitors::list() -> Vec<Monitor>` (EnumDisplayMonitors + GetMonitorInfoW, physical px, virtual-screen coordinates) and `monitors::sort_monitors(v: Vec<Monitor>) -> Vec<Monitor>`, which puts the primary first, then the rest by `(left, top)`. **Monitor index `i` ↔ window label `wallpaper-{i}` everywhere.**
  - `desktop::DesktopTree { progman: isize, defview_parent: Option<isize>, defview: Option<isize>, progman_child_workerw: Option<isize>, workerw_after_defview_host: Option<isize> }`
  - `desktop::Target { parent: isize, insert_below: Option<isize> }`
  - `desktop::choose_target(t: &DesktopTree) -> Option<Target>`:
    - 24H2+: `progman_child_workerw.is_some()` and `defview_parent == Some(progman)` → `Target { parent: progman, insert_below: defview }`
    - classic: `workerw_after_defview_host = Some(w)` → `Target { parent: w, insert_below: None }`
    - otherwise → `None`
  - `desktop::attach(hwnd: isize, monitor: Rect) -> Result<(), String>`
  - `wallpapers::rebuild(app: &AppHandle)`, `wallpapers::destroy_all(app: &AppHandle)`

- [ ] **Step 1: Write the failing tests** for `choose_target` (the three cases above, plus "both shapes present → 24H2 wins") and for `sort_monitors` (`[{left:1920}, {left:-1920}, {primary, left:0}]` → primary, then -1920, then 1920).
- [ ] **Step 2: Run** `cargo test`. Expected: FAIL.
- [ ] **Step 3: Implement `choose_target` and `sort_monitors`.** Run the tests. Expected: PASS.
- [ ] **Step 4: Implement `desktop::attach`:**
  1. `FindWindowW("Progman")`. `SendMessageTimeoutW(progman, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1000)` makes sure the WorkerW exists.
  2. Build a `DesktopTree`: the parent of `SHELLDLL_DefView` (search Progman's children first, then `EnumWindows` over top-level WorkerWs), Progman's child `WorkerW`, and the top-level `WorkerW` that follows the DefView host (`FindWindowExW(None, host, "WorkerW", None)`). Then call `choose_target`. A `None` returns `Err("desktop layout not recognised")`.
  3. Change the window style to `WS_CHILD | WS_VISIBLE`, removing `WS_POPUP | WS_CAPTION | WS_THICKFRAME`. Add `WS_EX_NOACTIVATE`. Then `SetParent(hwnd, parent)`.
  4. Convert the monitor rect into parent client coordinates with `MapWindowPoints(HWND_DESKTOP, parent, …)`. Then call `SetWindowPos(hwnd, insert_below.unwrap_or(HWND_TOP), …, SWP_NOACTIVATE | SWP_SHOWWINDOW)`. On the 24H2 path, `insert_after = defview` puts us directly *below* the icons.
  - If the window is attached but invisible on the 24H2 path, add `WS_EX_LAYERED` with `SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA)`, then check again.
- [ ] **Step 5: Implement `wallpapers::rebuild`.** First call `destroy_all`. Then, for each `monitors::list()` entry `i`, build a `WebviewWindowBuilder` with label `wallpaper-{i}`, `WebviewUrl::App("wallpaper.html")`, `decorations(false)`, `skip_taskbar(true)`, `focused(false)`, `visible(false)`, `shadow(false)`. Then run `desktop::attach(hwnd, rect)` inside `app.run_on_main_thread`. Store the monitors in `AppState.monitors`, and set `paused = vec![false; n]`. `destroy_all` closes every window whose label starts with `wallpaper-`. For now, call `rebuild` from setup unconditionally.
- [ ] **Step 6:** Temporary test page: `src/wallpaper.ts` paints a gradient with large text "PaperLite test" (removed in Task 5).
- [ ] **Step 7: Verify** with `npm run tauri dev`:
  - Every monitor shows the gradient **behind** the desktop icons.
  - The icons can still be clicked, dragged and right-clicked.
  - The wallpaper windows are not in Alt+Tab or the taskbar.
  - Note in the commit message which `Target` branch ran.
- [ ] **Step 8: Commit.** `git commit -m "feat: attach wallpaper windows behind desktop icons (24H2 + classic)"`

---

### Task 4: Desktop lifecycle (Explorer restart, display changes, clean exit)

**Files:**
- Create: `src-tauri/src/sysevents.rs`
- Modify: `src-tauri/src/desktop.rs`, `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `wallpapers::rebuild`, `wallpapers::destroy_all`.
- Produces:
  - `sysevents::SysEvent { ExplorerRestarted, DisplayChanged, Locked(bool), DisplayOn(bool), Resumed }` (Debug, Clone, Copy)
  - `sysevents::start(on_event: impl Fn(SysEvent) + Send + 'static)`. It runs on its **own thread**: it registers a window class, creates a hidden top-level window (not message-only, because those don't get broadcasts), and pumps messages. Mapping:
    - `RegisterWindowMessageW("TaskbarCreated")` → `ExplorerRestarted`
    - `WM_DISPLAYCHANGE`, `WM_DPICHANGED`, and `WM_SETTINGCHANGE` with `SPI_SETWORKAREA` → `DisplayChanged`
    - `WTSRegisterSessionNotification` + `WM_WTSSESSION_CHANGE` with `WTS_SESSION_LOCK`/`UNLOCK` → `Locked(true/false)`
    - `RegisterPowerSettingNotification(GUID_CONSOLE_DISPLAY_STATE)`, where data 0 → `DisplayOn(false)` and 1 or 2 → `DisplayOn(true)`
    - `WM_POWERBROADCAST` with `PBT_APMRESUMEAUTOMATIC` → `Resumed`
  - `desktop::should_reapply_wallpaper(background_type: Option<u32>, wallpaper_path: &str) -> bool`
  - `desktop::refresh_desktop()`

- [ ] **Step 1: Write the failing tests** for `should_reapply_wallpaper`. `BackgroundType` is the `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers` value: 0 picture, 1 solid colour, 2 slideshow, 3 Spotlight.

```rust
assert!( should_reapply_wallpaper(Some(0), "C:\\w.jpg"));
assert!( should_reapply_wallpaper(None,    "C:\\w.jpg"));
assert!(!should_reapply_wallpaper(Some(0), ""));
assert!(!should_reapply_wallpaper(Some(1), "C:\\w.jpg"));
assert!(!should_reapply_wallpaper(Some(2), "C:\\w.jpg"));
assert!(!should_reapply_wallpaper(Some(3), "C:\\w.jpg"));
```

- [ ] **Step 2: Run** `cargo test`. Expected: FAIL. **Step 3: Implement** it. Run again. Expected: PASS.
- [ ] **Step 4: Implement `refresh_desktop()`.** Call `RedrawWindow` with `RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW` on Progman and on every top-level `WorkerW`. Then read `BackgroundType` and `SPI_GETDESKWALLPAPER`. If `should_reapply_wallpaper`, re-set the **same** path with `SPI_SETDESKWALLPAPER` (flag `SPIF_SENDCHANGE` only, no ini write).
- [ ] **Step 5: Wire it in `lib.rs`.**
  - `sysevents::start`: `ExplorerRestarted` and `DisplayChanged` go into a 500 ms debounce, then `wallpapers::rebuild`. For now, log the other events (Task 8 consumes them).
  - `RunEvent::Exit` → `destroy_all` + `refresh_desktop`.
  - `std::panic::set_hook`: best-effort `refresh_desktop`, then the default hook.
  - Temporary: closing the `main` window calls `app.exit(0)`. Task 9 replaces this.
- [ ] **Step 6: Verify** with `npm run tauri dev`:
  - `taskkill /f /im explorer.exe && start explorer.exe`: the wallpaper comes back within ~2 s.
  - **Review Focus 4:** change the resolution, change the scaling to 150%, and unplug and re-plug a second monitor if you have one. After each change there is exactly one test window per monitor, filling it.
  - Close the main window: the normal Windows wallpaper is back, with no black or frozen frame.
  - Repeat with a Slideshow background: the slideshow setting is unchanged afterwards.
- [ ] **Step 7: Commit.** `git commit -m "feat: re-attach on Explorer restart/display change, clean desktop on exit"`

---

### Task 5: Wallpaper rendering

**Files:**
- Create: `src/types.ts`, `src/media.ts`, `src/media.test.ts`, `src-tauri/src/commands.rs`, `src-tauri/capabilities/wallpaper.json`, `src-tauri/capabilities/main.json` (replacing the scaffold's `default.json`)
- Modify: `src/wallpaper.ts`, `src-tauri/src/wallpapers.rs`, `src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` (tauri feature `protocol-asset`)

**Interfaces:**
- Consumes: `AppState`, `Settings`, `resolve`.
- Produces:
  - Rust `wallpapers::WallpaperState { path: Option<String>, kind: Option<Kind>, fit: Fit, muted: bool, paused: bool }` (serde camelCase)
  - `wallpapers::state_for(s: &AppState, index: usize) -> WallpaperState`: `muted = settings.muted || !monitors[index].primary`, and `paused = manual_pause || paused.get(index) == Some(&true)`. When `error.is_some()`, `path` and `kind` are `None`.
  - `wallpapers::broadcast(app: &AppHandle)` emits `"wallpaper:state"` with `state_for(i)` to each `wallpaper-{i}`.
  - `wallpapers::refresh(app: &AppHandle)`:
    - If `resolve` gives `Ok(Some)`: rebuild when the number of wallpaper windows differs from the number of monitors, otherwise broadcast.
    - Otherwise: `destroy_all` + `refresh_desktop`.
  - The `rebuild` from setup is replaced by `refresh`. Windows exist only while there is a valid wallpaper.
  - Command `wallpaper_init(window: WebviewWindow, state: State<Mutex<AppState>>) -> WallpaperState`. It parses `i` from the label `wallpaper-{i}`.
  - At startup, if the path is valid, `app.asset_protocol_scope().allow_file(path)`.
  - TS `src/types.ts`: `Kind = "video" | "image"`, `Fit = "cover" | "contain" | "fill"`, `Settings { wallpaperPath: string | null; kind: Kind | null; fit: Fit; muted: boolean }`, `WallpaperState { path: string | null; kind: Kind | null; fit: Fit; muted: boolean; paused: boolean }`, `AppStatus { settings: Settings; error: string | null }`.
  - TS `applyState(root: HTMLElement, s: WallpaperState, toSrc: (path: string) => string): void`.

- [ ] **Step 1: Write the failing tests:** Rust tests for `state_for`, then `src/media.test.ts`.
  - Rust: secondary monitor muted even when `settings.muted == false`; primary follows the setting; `manual_pause` → paused on every index; `paused[1]` only affects index 1; an `error` hides the path.
  - TS: mock `HTMLMediaElement.prototype.play` (returning a resolved promise) and `HTMLMediaElement.prototype.pause` with `vi.spyOn`. Use `toSrc = p => "asset://" + p`.

```ts
it("video: one <video> with loop, muted, playsinline and object-fit", ...)   // root.querySelector("video")!.loop === true, .muted === true, style.objectFit === "cover", src === "asset://C:/a.mp4"
it("image: one <img> with object-fit contain", ...)
it("switching video -> image removes the video", ...)
it("changing only fit keeps the same element (no restart)", ...)           // same node identity before/after
it("path null empties root", ...)
it("paused video calls pause(); unpaused calls play()", ...)
it("paused image is visibility:hidden; unpaused visible", ...)            // GIF can't pause, so hide
it("muted false sets video.muted false", ...)
```

- [ ] **Step 2: Run** `npm test` and `cargo test`. Expected: FAIL.
- [ ] **Step 3: Implement** `state_for`, `broadcast`, `refresh`, `wallpaper_init`, and `applyState`. `applyState` reuses the existing element when `path` and `kind` haven't changed, and sets `autoplay`, `loop`, `muted`, `playsInline`, and `style.objectFit`, `width/height: 100%`. `src/wallpaper.ts` does this on load: `invoke("wallpaper_init")` → `applyState(root, s, convertFileSrc)`, then `listen("wallpaper:state", e => applyState(...))`. Remove the Task 3 test page.
- [ ] **Step 4: Config.**
  - `tauri.conf.json` `app.security.assetProtocol = { enable: true, scope: [] }`.
  - CSP: `default-src 'self'; img-src 'self' asset: http://asset.localhost data:; media-src 'self' asset: http://asset.localhost; style-src 'self' 'unsafe-inline'; connect-src ipc: http://ipc.localhost`.
  - Capabilities: `wallpaper.json` (windows `["wallpaper-*"]`, `core:event:default` only); `main.json` (windows `["main"]`, `core:default`).
- [ ] **Step 5: Run** the tests. Expected: PASS.
- [ ] **Step 6: Verify manually.** Quit the app. Write `%APPDATA%\com.akshayjg.paperlite\settings.json` by hand: `{"settings":{"wallpaperPath":"D:\\Vids\\my #1 100% ü.mp4","kind":"video","fit":"cover","muted":true}}`. Then check, with `npm run tauri dev`:
  - The video loops behind the icons on every monitor (**Review Focus 3**).
  - A 1 GB+ file starts within ~2 s and loops without memory climbing in Task Manager.
  - A GIF and a PNG also work.
  - With a path to a missing file, no wallpaper windows appear and the normal wallpaper shows (**Review Focus 1**).
- [ ] **Step 7: Commit.** `git commit -m "feat: render video/GIF/image wallpaper with fit modes"`

---

### Task 6: Settings window and autostart

**Files:**
- Create: `src/probe.ts`, `src/settings.css`
- Modify: `index.html`, `src/settings.ts` (renamed from the scaffold's `main.ts`), `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`, `src-tauri/capabilities/main.json`, `src-tauri/Cargo.toml` + `package.json` (`tauri-plugin-dialog`, `tauri-plugin-autostart`, `@tauri-apps/plugin-dialog`, `@tauri-apps/plugin-autostart`)

**Interfaces:**
- Consumes: `kind_for_path`, `settings::save`, `wallpapers::refresh`, `AppStatus` (TS).
- Produces these Rust commands (all return `Result<_, String>` with the `WallpaperError` text):
  - `get_status() -> AppStatus { settings: Settings, error: Option<String> }`
  - `prepare_wallpaper(path: String) -> Kind`: runs `kind_for_path` + `asset_protocol_scope().allow_file`. It does **not** save.
  - `set_wallpaper(path: String) -> AppStatus`: validate, allow, save, clear `error`, `wallpapers::refresh`, then emit `"settings:changed"` (AppStatus) to `main`.
  - `update_settings(fit: Option<Fit>, muted: Option<bool>) -> AppStatus`: save, `broadcast`, emit `"settings:changed"`.
  - TS: `probeMedia(src: string, kind: Kind, timeoutMs = 10000): Promise<void>`. It rejects with `"This video can't play on this PC. Try an H.264 MP4 or a WebM file."` (or `"This image can't be opened."`) on `error` or timeout.
  - Autostart: Rust registers `tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None)`. The UI uses the JS `enable`/`disable`/`isEnabled` directly, so it isn't stored in `Settings`.

- [ ] **Step 1: Build the page.**
  - Show the current file name and kind, or "No wallpaper set".
  - A **Choose file…** button: `open({ filters: [{ name: "Wallpapers", extensions: [the Global Constraints list] }] })`.
  - A drop zone using `getCurrentWebview().onDragDropEvent` on `type === "drop"`, taking the first path.
  - A **Scaling** select: Fill / Fit / Stretch.
  - A **Mute video** checkbox and a **Start with Windows** checkbox.
  - A red error line.
  - Plain `settings.css`, no theming.
- [ ] **Step 2: Apply flow.** `prepare_wallpaper(path)` → `probeMedia(convertFileSrc(path), kind)` → `set_wallpaper(path)`. Any rejection shows in the error line, and the current wallpaper stays unchanged. On load, `get_status()` renders the settings, including a startup `error` such as a missing file.
- [ ] **Step 3: Capabilities.** Add `dialog:allow-open`, `autostart:allow-enable`, `autostart:allow-disable`, `autostart:allow-is-enabled` to `main.json`.
- [ ] **Step 4: Verify** with `npm run tauri dev`:
  - Picking an MP4 changes every monitor without restarting the app.
  - Dropping a PNG onto the window works.
  - Picking an HEVC `.mp4` (on a PC without the HEVC extension) shows the "can't play" error, and the old wallpaper stays.
  - Picking a `.mkv` is blocked by the filter. Dragging one in shows the "can't use .mkv" error.
  - Fill, Fit and Stretch visibly change the wallpaper.
  - Unmute: sound plays once (primary monitor only).
  - "Start with Windows" adds or removes a `PaperLite` entry in Task Manager → Startup apps.
  - Restarting the app restores everything.
- [ ] **Step 5: Commit.** `git commit -m "feat: settings window (pick/drop file, scaling, mute, autostart)"`

---

### Task 7: Pause decision (pure logic)

**Files:**
- Create: `src-tauri/src/occlusion.rs`

**Interfaces:**
- Consumes: `Rect`.
- Produces:
  - `occlusion::WinInfo { rect: Rect, monitor: Option<usize>, maximized: bool, visible: bool, minimized: bool, cloaked: bool, tool_window: bool, click_through: bool, ignored: bool }`. Here `ignored` means a shell window or one of ours.
  - `occlusion::SystemState { fullscreen_app: bool, locked: bool, display_off: bool }` (Default, Copy)
  - `occlusion::paused_monitors(monitors: &[Rect], windows: &[WinInfo], sys: SystemState) -> Vec<bool>`
    - Any `sys` flag → every monitor is paused.
    - Otherwise, skip windows that are `!visible`, `minimized`, `cloaked`, `tool_window`, `click_through` or `ignored`.
    - Monitor `i` is paused if a remaining window has `maximized && monitor == Some(i)`, or its `rect.contains(&monitors[i])`.

- [ ] **Step 1: Write the failing tests.** Use `fn win(l,t,r,b) -> WinInfo` (visible, everything else false or None) and the monitors `A = (0,0,1920,1080)`, `B = (-1920,0,0,1080)`.

```rust
no_windows_nothing_paused                      // [false,false]
maximized_on_b_pauses_only_b                   // maximized, monitor Some(1), rect (-1928,-8,8,1048) -> [false,true]
borderless_fullscreen_on_a_pauses_a            // rect == A, not maximized -> [true,false]
slightly_smaller_window_does_not_pause         // (0,0,1919,1080) -> [false,false]
window_spanning_both_pauses_both               // (-1920,0,1920,1080) -> [true,true]
minimized_maximized_window_ignored             // maximized+minimized on A -> [false,false]
cloaked_window_ignored                         // e.g. suspended UWP covering A
tool_window_ignored
click_through_fullscreen_overlay_ignored       // Review Focus 2: rect == A, click_through -> [false,false]
own_or_shell_window_ignored                    // ignored: true, rect == A
fullscreen_app_pauses_all                      // sys.fullscreen_app -> [true,true]
locked_pauses_all
display_off_pauses_all
```

- [ ] **Step 2: Run** `cargo test occlusion`. Expected: FAIL. **Step 3: Implement.** **Step 4: Run** again. Expected: PASS.
- [ ] **Step 5: Commit.** `git commit -m "feat: per-monitor pause decision"`

---

### Task 8: Pause wiring (Win32 snapshot, hooks, system events)

**Files:**
- Create: `src-tauri/src/occlusion_win.rs`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/src/state.rs` (add `sys: SystemState`)

**Interfaces:**
- Consumes: `paused_monitors`, `WinInfo`, `SystemState`, `SysEvent`, `AppState.monitors`, `wallpapers::broadcast`.
- Produces:
  - `occlusion_win::snapshot(monitors: &[Monitor]) -> Vec<WinInfo>`, built from `EnumWindows`:
    - `visible` = `IsWindowVisible`; `minimized` = `IsIconic`; `maximized` = `IsZoomed`
    - `cloaked` = `DwmGetWindowAttribute(DWMWA_CLOAKED) != 0`
    - `tool_window` = `WS_EX_TOOLWINDOW`; `click_through` = `WS_EX_TRANSPARENT`
    - `ignored` = class is `Progman`, `WorkerW`, `Shell_TrayWnd` or `Shell_SecondaryTrayWnd`, or the window's PID == `std::process::id()`
    - `monitor` = the index of `MonitorFromWindow` within `monitors`
  - `occlusion_win::fullscreen_app() -> bool`: `SHQueryUserNotificationState` is `QUNS_RUNNING_D3D_FULL_SCREEN`, `QUNS_PRESENTATION_MODE` or `QUNS_BUSY`.
  - `occlusion_win::start(app: AppHandle)`:
    - Installs `SetWinEventHook` (out-of-context) for `EVENT_SYSTEM_FOREGROUND`, `EVENT_SYSTEM_MINIMIZESTART`/`END`, and `EVENT_OBJECT_LOCATIONCHANGE` (filter to `idObject == OBJID_WINDOW` and top-level windows). The hooks run on a dedicated thread with its own message loop, and each one sends a tick into a channel.
    - A worker thread loops: `recv_timeout(1 s)`. On a tick, sleep 150 ms and drain the channel. Then recompute `paused_monitors` from `snapshot`, with `sys.fullscreen_app = fullscreen_app()`.
    - Only when `AppState.paused` changes: store the new value and call `wallpapers::broadcast`.
  - Extend Task 4's handler: `Locked(b)` → `sys.locked = b`; `DisplayOn(b)` → `sys.display_off = !b`; then tick the worker. `Resumed` → `broadcast`. `applyState` calls `play()` on every unpaused state, so a frozen video restarts.

- [ ] **Step 1: Implement** the Interfaces above. All the logic is in Task 7's tested function, so this task is OS glue only.
- [ ] **Step 2: Verify** with `npm run tauri dev`, playing a 1080p video:
  - Maximize Notepad on monitor 1: only monitor 1 pauses, within ~0.5 s. Restore it: monitor 1 resumes.
  - F11 full-screen in a browser: monitors pause.
  - A full-screen game: all monitors pause. While paused, PaperLite's processes (app + WebView2) show ~0% CPU and GPU in Task Manager.
  - Open the Discord or NVIDIA overlay, or the Xbox Game Bar: the wallpaper keeps playing.
  - **Review Focus 5:** lock with Win+L, then unlock: the video is playing again. Sleep and wake the PC: the video is playing again.
  - Turn the display off and on again: it resumes.
- [ ] **Step 3: Commit.** `git commit -m "feat: auto-pause when desktop is hidden"`

---

### Task 9: Tray, single instance, window behaviour

**Files:**
- Create: `src-tauri/src/tray.rs`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json` (main window `visible: false`), `src-tauri/Cargo.toml` (tauri feature `tray-icon`, `tauri-plugin-single-instance`)

**Interfaces:**
- Consumes: `AppState.manual_pause`, `wallpapers::broadcast`.
- Produces: `tray::create(app: &AppHandle) -> tauri::Result<()>`.
  - Menu ids: `toggle-pause` (text "Pause" / "Resume", matching `manual_pause`), `settings` ("Open settings"), `quit` ("Quit").
  - Left-click on the icon = open settings. Tooltip "PaperLite".
  - Use the default app icon for now.
  - Helper `fn show_settings(app: &AppHandle)`: show, unminimize, focus `main`.

- [ ] **Step 1: Implement.**
  - `tauri_plugin_single_instance::init(|app, _, _| show_settings(app))` must be the **first** plugin registered.
  - `toggle-pause` flips `manual_pause`, updates the menu text, and calls `broadcast`. `quit` → `app.exit(0)`.
  - Replace Task 4's temporary close handler: `CloseRequested` on `main` → `api.prevent_close()` + hide.
  - In setup, show settings only when `settings.wallpaper_path` is `None` or `error` is `Some`.
- [ ] **Step 2: Verify:**
  - First launch (delete `settings.json`): the settings window opens.
  - With a wallpaper set, a relaunch shows only the tray icon.
  - Launching the exe a second time focuses the existing settings window, with no second set of wallpapers.
  - Closing settings keeps the wallpaper running.
  - Tray Pause freezes the video, and a maximize/restore does not resume it. Resume plays it.
  - Tray Quit restores the normal desktop.
- [ ] **Step 3: Commit.** `git commit -m "feat: tray menu, single instance, hide-on-close settings"`

---

### Task 10: Installer, auto-update, release pipeline

**Files:**
- Create: `src-tauri/src/updater.rs`, `.github/workflows/release.yml`, `README.md`, app icons (`npm run tauri icon <placeholder 1024px png>`)
- Modify: `src-tauri/tauri.conf.json`, `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml` (`tauri-plugin-updater`, `tokio` with feature `time`)

**Interfaces:**
- Consumes: `wallpapers::destroy_all`, `desktop::refresh_desktop`.
- Produces: `updater::start(app: AppHandle)`.
  - It waits 30 s, then checks, then repeats every 24 h.
  - If an update is found, it asks: title "Update available", message `"PaperLite {version} is available. Install and restart now?"`, buttons "Install" / "Later". Use the dialog plugin's non-blocking `show` callback, not `blocking_show`, on the async runtime.
  - On Install: `destroy_all` + `refresh_desktop`, then `download_and_install`, then `app.restart()`.
  - Check errors are only logged with `eprintln!`, because being offline is normal.

- [ ] **Step 1: OWNER, before anything is pushed.** Ask the owner to:
  - Choose a license. The repo becomes public.
  - Approve creating the repo. Then run `gh repo create akshayjg/PaperLite --public --source . --push`.
  - Run `npm run tauri signer generate -- -w %USERPROFILE%\.tauri\paperlite.key`, keep the key outside the repo, and give you the **public** key.
  - Run `gh secret set TAURI_SIGNING_PRIVATE_KEY < %USERPROFILE%\.tauri\paperlite.key` and `gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
  - Do not create the repo or push without the owner's explicit yes.
- [ ] **Step 2: Config.** In `tauri.conf.json`:
  - `bundle.targets: ["nsis"]`, `bundle.publisher: "akshayjg"`, `bundle.createUpdaterArtifacts: true`
  - `bundle.windows.nsis.installMode: "currentUser"`, `bundle.windows.webviewInstallMode: { "type": "downloadBootstrapper" }`
  - `plugins.updater: { pubkey: "<owner's public key>", endpoints: ["https://github.com/akshayjg/PaperLite/releases/latest/download/latest.json"], windows: { installMode: "passive" } }`
  - Add `updater:default` to `main.json`. Register the plugin and call `updater::start` in setup.
- [ ] **Step 3: `release.yml`.** On push of tags `v*`, on `windows-latest`: checkout, Node LTS, Rust stable, `npm ci`. Then `tauri-apps/tauri-action@v0` with env `GITHUB_TOKEN`, `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and with `tagName: v__VERSION__`, `releaseName: "PaperLite v__VERSION__"`, `releaseDraft: true`, `includeUpdaterJson: true`. Set `permissions: contents: write`.
- [ ] **Step 4: `README.md`.**
  - What it does, and the supported formats (the Global Constraints list; HEVC needs Microsoft's HEVC extension).
  - Install from Releases.
  - **SmartScreen:** the app is unsigned, so click "More info → Run anyway".
  - Build from source (`npm ci`, `npm run tauri dev`) and the license.
- [ ] **Step 5: Verify the local build.** Set `TAURI_SIGNING_PRIVATE_KEY` and its password in the shell, then run `npm run tauri build`. Expected: `src-tauri/target/release/bundle/nsis/PaperLite_0.1.0_x64-setup.exe` plus a `.sig` file. Then:
  - Install as a standard user: no UAC prompt, a Start-menu entry, and the app runs.
  - Uninstall from Settings → Apps: the app is gone, and the desktop shows the normal wallpaper.
- [ ] **Step 6: Commit.** `git commit -m "feat: NSIS installer, auto-updater, release workflow"`
- [ ] **Step 7: Release test (OWNER approves each push).**
  1. Tag `v0.1.0`, then push. CI makes a draft release with the installer and `latest.json`. The owner publishes it.
  2. Install 0.1.0.
  3. Bump `package.json` to `0.1.1`, commit, tag, push, and publish.
  4. Start 0.1.0: within ~30 s it offers 0.1.1. Install → the app restarts as 0.1.1, the wallpaper comes back, and the settings are kept.
- [ ] **Step 8: Acceptance pass (spec success criteria).** Run the checks from Tasks 3, 4, 5 and 8 on:
  - this machine (new layout)
  - a **Windows 10 22H2** VM and a **Windows 11 23H2** VM (classic layout; one or two monitors in the VM)

  Write the results, including which `Target` branch ran, into `docs/superpowers/plans/2026-12-23-paperlite-wallpaper-results.md`, then commit.
