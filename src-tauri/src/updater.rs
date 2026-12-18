//! Updates pulled from the app: Settings > Updates checks the update address
//! in tauri.conf.json, and installs a newer signed installer if there is one.
//! Nothing is checked unless you press the button.

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::error::AppError;

/// The update found by the last check, kept until it is installed.
#[derive(Default)]
pub struct PendingUpdate(pub Mutex<Option<Update>>);

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    /// Version running now.
    pub current: String,
    /// Newer version on offer, or None when this one is the newest.
    pub available: Option<String>,
    /// Release notes for the newer version.
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct Progress {
    downloaded: u64,
    total: Option<u64>,
}

fn service(e: impl std::fmt::Display) -> AppError {
    AppError::Service(format!("Update check failed: {e}"))
}

#[tauri::command]
pub async fn check_for_update(
    app: AppHandle,
    pending: State<'_, PendingUpdate>,
) -> Result<UpdateInfo, AppError> {
    let current = app.package_info().version.to_string();
    let update = app
        .updater()
        .map_err(service)?
        .check()
        .await
        .map_err(service)?;
    let info = UpdateInfo {
        current,
        available: update.as_ref().map(|u| u.version.clone()),
        notes: update.as_ref().and_then(|u| u.body.clone()),
    };
    *pending.0.lock().unwrap_or_else(|p| p.into_inner()) = update;
    Ok(info)
}

/// Downloads the update found by the last check, checks its signature and
/// runs the installer. On Windows the app closes and opens again on its own.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), AppError> {
    let update = app
        .state::<PendingUpdate>()
        .0
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .take()
        .ok_or_else(|| AppError::Invalid("Check for updates first.".into()))?;
    let mut downloaded = 0u64;
    let progress_app = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = progress_app.emit("update-progress", Progress { downloaded, total });
            },
            || {},
        )
        .await
        .map_err(|e| AppError::Service(format!("Update failed: {e}")))?;
    // Reached on systems where the installer doesn't close the app itself.
    app.restart();
}
