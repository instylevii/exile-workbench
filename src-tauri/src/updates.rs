//! Checks GitHub for new versions. Nothing is installed until the user clicks the button.

use crate::App;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// Sooner after a failure, for example when the PC starts before its network is ready.
const RETRY_AFTER: Duration = Duration::from_secs(10 * 60);

async fn find(app: &AppHandle) -> Result<Option<Update>, String> {
    let problem = |e| format!("Couldn't check for updates: {e}");
    app.updater()
        .map_err(problem)?
        .check()
        .await
        .map_err(problem)
}

/// Looks for a newer version, and tells the window and tray when there is one.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> Result<Option<String>, String> {
    let version = find(&app).await?.map(|u| u.version);
    let state = app.state::<App>();
    let old = std::mem::replace(&mut *state.update.lock().unwrap(), version.clone());
    if old != version {
        if let Some(item) = state.update_item.lock().unwrap().as_ref() {
            let _ = item.set_text(match &version {
                Some(v) => format!("Update Available: v{v}"),
                None => "Check for Updates".into(),
            });
        }
        let _ = app.emit("settings-changed", ());
    }
    Ok(version)
}

/// Downloads the update, checks its signature and starts the installer, which restarts the app.
/// Tells the window how much is downloaded, as a percentage, whenever that changes.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let update = find(&app)
        .await?
        .ok_or("You already have the latest version.")?;
    let (done, last) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let progress = |size: usize, total: Option<u64>| {
        let done = done.fetch_add(size, Ordering::Relaxed) + size;
        let Some(total) = total.filter(|t| *t > 0) else {
            return;
        };
        let percent = (done as u64 * 100 / total).min(100) as usize;
        if last.swap(percent, Ordering::Relaxed) != percent {
            let _ = app.emit_to("main", "update-progress", percent);
        }
    };
    update
        .download_and_install(progress, || {})
        .await
        .map_err(|e| format!("Couldn't install the update: {e}"))
}

pub fn watch(app: AppHandle) {
    thread::spawn(move || loop {
        let mut wait = CHECK_EVERY;
        if app.state::<App>().settings().check_updates
            && tauri::async_runtime::block_on(check_for_update(app.clone())).is_err()
        {
            wait = RETRY_AFTER;
        }
        thread::sleep(wait);
    });
}
