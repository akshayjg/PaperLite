# PaperLite widgets: design (short)

Approved by the owner on 2026-12-24 ("yes do all those"). Turns the widgets spike (commit 2f3eebb) into a real feature.

## Intent
Basic desktop widgets drawn on the wallpaper (behind the icons, never blocking clicks): a clock with the date, and system stats (CPU with a small graph, RAM, network down/up). The owner wants them configurable; styling waits for the themes phase.

## Goals
- On/off switch per widget in Settings (clock, system stats).
- A corner picker per widget: top-left, top-right, bottom-left, bottom-right.
- Main monitor only by default; one switch shows them on every monitor.
- Defaults: clock on, top-right; stats on, bottom-right; main monitor only.

## Non-goals
Free dragging, per-monitor placement, sizes, styling (themes phase), more widget types.

## Approaches
1. **Corner picker (chosen by the owner)**: a select per widget; two widgets in one corner stack. Simple, predictable, no edit mode.
2. Drag mode: an "arrange" mode where the wallpaper window takes clicks. Needs a click-through toggle on a window behind the icons. Too much for "basic things".
3. Pixel offsets in Settings: flexible but fiddly to use.

## Design
- `Settings` gains `clock: WidgetPlace`, `stats: WidgetPlace` (`{ enabled, corner }`) and `widgetsAllMonitors: bool`. Old settings files get the defaults (serde `default`).
- `WallpaperState` gains `clock` and `stats`: the corner to draw in, or `null` to hide. Worked out in Rust (`state_for`): hidden if disabled, or on a non-primary monitor while `widgetsAllMonitors` is off.
- The page keeps four corner columns; each widget moves into its corner's column, so two widgets in one corner stack.
- `update_settings` takes optional `clock`, `stats`, `widgetsAllMonitors`.
- The stats thread skips sending while stats are off.

## Left to the builder / limits
- Fixed margins (48px sides, 40px top, 96px bottom for the taskbar); a taskbar on the top or sides may overlap a widget.
- Widgets live in the wallpaper windows, so they show only while a wallpaper is set.
