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

## Releasing

One-time setup:

1. `npx tauri signer generate -w "$env:USERPROFILE\.tauri\paperlite.key"` (PowerShell; `npm run tauri -- …`
   fails there because PowerShell swallows the `--`). Keep the key and its
   password safe and out of the repo. If they're lost, installed copies can never update again.
2. Add GitHub secrets: `Get-Content -Raw "$env:USERPROFILE\.tauri\paperlite.key" | gh secret set TAURI_SIGNING_PRIVATE_KEY`
   and `gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (it prompts for the password).
3. Put the **public** key (`paperlite.key.pub`) in `src-tauri/tauri.conf.json` →
   `plugins.updater.pubkey`. The release workflow refuses to run until you do.

Each release:

1. Bump `version` in `package.json` and commit.
2. `git tag vX.Y.Z && git push --tags`. CI builds the installer and creates a **draft** release.
3. **Publish the draft.** Installed copies only see published releases.

## License

Not chosen yet.
