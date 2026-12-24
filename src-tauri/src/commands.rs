//! Commands for the settings window. Async on purpose: sync commands run on the main thread,
//! and creating wallpaper windows from there can deadlock WebView2 on Windows.

use crate::settings::{self, Fit, Kind, Settings, WidgetPlace};
use crate::{state::AppState, wallpapers};
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub settings: Settings,
    pub error: Option<String>,
}

fn status(s: &AppState) -> AppStatus {
    AppStatus { settings: s.settings.clone(), error: s.error.clone() }
}

/// Saves after `change`, then tells the settings window.
fn update(app: &AppHandle, change: impl FnOnce(&mut AppState)) -> Result<AppStatus, String> {
    let state = app.state::<Mutex<AppState>>();
    let st = {
        let mut s = state.lock().unwrap();
        change(&mut s);
        settings::save(app, &s.settings)?;
        status(&s)
    };
    let _ = app.emit_to("main", "settings:changed", &st);
    Ok(st)
}

#[tauri::command]
pub async fn get_status(app: AppHandle) -> AppStatus {
    status(&app.state::<Mutex<AppState>>().lock().unwrap())
}

/// Validates the file and lets the webviews read it. Does not save anything.
#[tauri::command]
pub async fn prepare_wallpaper(app: AppHandle, path: String) -> Result<Kind, String> {
    let kind = settings::kind_for_path(Path::new(&path)).map_err(|e| e.to_string())?;
    app.asset_protocol_scope().allow_file(&path).map_err(|e| e.to_string())?;
    Ok(kind)
}

#[tauri::command]
pub async fn set_wallpaper(app: AppHandle, path: String) -> Result<AppStatus, String> {
    let kind = prepare_wallpaper(app.clone(), path.clone()).await?;
    let st = update(&app, |s| {
        s.settings.wallpaper_path = Some(path);
        s.settings.kind = Some(kind);
        s.error = None;
    })?;
    wallpapers::refresh(&app);
    Ok(st)
}

#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    fit: Option<Fit>,
    muted: Option<bool>,
    clock: Option<WidgetPlace>,
    stats: Option<WidgetPlace>,
    widgets_all_monitors: Option<bool>,
) -> Result<AppStatus, String> {
    let st = update(&app, |s| {
        if let Some(c) = clock {
            s.settings.clock = c;
        }
        if let Some(c) = stats {
            s.settings.stats = c;
        }
        if let Some(a) = widgets_all_monitors {
            s.settings.widgets_all_monitors = a;
        }
        if let Some(f) = fit {
            s.settings.fit = f;
        }
        if let Some(m) = muted {
            s.settings.muted = m;
        }
    })?;
    wallpapers::broadcast(&app);
    Ok(st)
}
