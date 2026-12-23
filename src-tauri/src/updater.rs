use crate::{desktop, occlusion_win, wallpapers};
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_updater::UpdaterExt;

/// Checks 30 s after launch, then every 24 h. Failures (e.g. offline) are only logged.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(30)).await;
        loop {
            // Don't pop a dialog over an exclusive full-screen game or a presentation.
            while occlusion_win::fullscreen_app() {
                tokio::time::sleep(Duration::from_secs(60)).await;
            }
            if let Err(e) = check(&app).await {
                eprintln!("[updater] {e}");
            }
            tokio::time::sleep(Duration::from_secs(24 * 60 * 60)).await;
        }
    });
}

async fn check(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let Some(update) = app.updater()?.check().await? else { return Ok(()) };

    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .message(format!("PaperLite {} is available. Install and restart now?", update.version))
        .title("Update available")
        .buttons(MessageDialogButtons::OkCancelCustom("Install".into(), "Later".into()))
        .show(move |install| {
            let _ = tx.send(install);
        });
    if !rx.await.unwrap_or(false) {
        return Ok(());
    }

    // Download while the wallpaper keeps playing; a slow or failed download leaves it untouched.
    let bytes = update.download(|_, _| {}, || {}).await?;
    // The installer replaces the exe, so leave a clean desktop first.
    if wallpapers::destroy_all(app) > 0 {
        desktop::refresh_desktop();
    }
    if let Err(e) = update.install(bytes) {
        wallpapers::refresh(app); // put the wallpaper back if the update failed
        return Err(e.into());
    }
    app.restart();
}
