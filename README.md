# PaperLite

Live wallpapers for Windows: put a video, GIF or image behind your desktop icons. PaperLite
pauses on its own when you can't see the desktop, so it stays out of the way of games and work.

## Features

- Video (MP4, M4V, WebM), animated GIF, or still image (PNG, JPG, WebP) as your wallpaper
- Scaling: Fill, Fit or Stretch
- Pauses automatically when a window is maximized or full screen, when the PC is locked, and when
  the screen is off, separately for each monitor
- Same wallpaper on every monitor
- Tray icon with Pause/Resume, Open settings and Quit
- Optional "Start with Windows"
- Updates itself (it asks before installing)

HEVC (H.265) videos only play if the PC has Microsoft's HEVC Video Extensions installed. H.264
MP4 or WebM always work.

## Install

1. Download `PaperLite_x.y.z_x64-setup.exe` from
   [Releases](https://github.com/akshayjg/PaperLite/releases/latest).
2. Run it. No admin rights are needed; it installs for your user only.

**Windows SmartScreen will warn "Windows protected your PC" / "unknown publisher".** PaperLite isn't
code-signed yet. Click **More info → Run anyway**.

Requires Windows 10 (1809 or later) or Windows 11, 64-bit. On Windows 10 the installer downloads
Microsoft Edge WebView2 if it's missing.

### Other wallpaper apps

Close other live-wallpaper apps (for example Lively Wallpaper or Wallpaper Engine) while using
PaperLite. They all draw in the same spot behind the icons, and whichever starts last wins.

## Build from source

Needs Node.js (LTS) and Rust (stable).

```sh
npm ci
npm run tauri dev       # run with hot reload
npm run test:all        # frontend + Rust tests
npm run tauri build     # installer in src-tauri/target/release/bundle/nsis/
```

Release builds sign the update files, so set `TAURI_SIGNING_PRIVATE_KEY` and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` first. To build an installer without them, run:
`npm run tauri build -- --config "{\"bundle\":{\"createUpdaterArtifacts\":false}}"`.

## License

Not chosen yet.
