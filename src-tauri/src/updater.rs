//! In-app updates (#101, ADR-0011): downloads the signed update package of a
//! release found by the engine's update check (crates/engine/src/updates.rs)
//! and installs it, only when the DJ confirms (never during a show by
//! itself). Only Windows and the Linux AppImage for now; macOS keeps
//! the notice with a download link until the app is signed (#201).

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Where tauri-action puts the signed `latest.json` of a release.
const RELEASE_DOWNLOAD: &str = "https://github.com/philippsimon/ai-disco/releases/download";

/// A downloaded update waiting to be installed.
#[derive(Default)]
pub struct Pending {
    update: Mutex<Option<(Update, Vec<u8>)>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    downloaded: u64,
    total: Option<u64>,
}

/// Whether this build can replace itself: Windows (NSIS/MSI) and the Linux
/// AppImage. A deb/rpm install is updated by the package manager, and macOS
/// needs a signed app first.
pub fn supported() -> bool {
    if cfg!(target_os = "windows") {
        true
    } else if cfg!(target_os = "linux") {
        std::env::var_os("APPIMAGE").is_some()
    } else {
        false
    }
}

/// `latest.json` of the release with this version (`0.4.0` or `0.4.0-test`).
pub fn manifest_url(version: &str) -> Option<String> {
    let ok = !version.is_empty()
        && version.len() <= 32
        && version.starts_with(|c: char| c.is_ascii_digit())
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    ok.then(|| format!("{RELEASE_DOWNLOAD}/v{version}/latest.json"))
}

#[tauri::command]
pub fn updates_can_install() -> bool {
    supported()
}

/// Downloads and verifies the update of `version`; emits `updates://progress`.
#[tauri::command]
pub async fn updates_download(
    app: AppHandle,
    pending: State<'_, Pending>,
    version: String,
) -> Result<(), String> {
    if !supported() {
        return Err("updates are not installed in-app on this system".into());
    }
    let url = manifest_url(&version).ok_or("not a version")?;
    let update = app
        .updater_builder()
        .endpoints(vec![url.parse().map_err(|e| format!("{e}"))?])
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?
        .ok_or("no newer version")?;
    let mut downloaded = 0u64;
    let events = app.clone();
    let bytes = update
        .download(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = events.emit("updates://progress", Progress { downloaded, total });
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;
    *pending.update.lock().unwrap() = Some((update, bytes));
    Ok(())
}

/// Installs the downloaded update and restarts the app. On Windows the
/// installer closes the app itself.
#[tauri::command]
pub fn updates_install(app: AppHandle, pending: State<'_, Pending>) -> Result<(), String> {
    let (update, bytes) = pending
        .update
        .lock()
        .unwrap()
        .take()
        .ok_or("nothing downloaded")?;
    update.install(bytes).map_err(|e| e.to_string())?;
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_urls_point_at_the_release_of_the_version() {
        assert_eq!(
            manifest_url("0.4.0").as_deref(),
            Some("https://github.com/philippsimon/ai-disco/releases/download/v0.4.0/latest.json")
        );
        assert_eq!(
            manifest_url("0.4.0-test").as_deref(),
            Some("https://github.com/philippsimon/ai-disco/releases/download/v0.4.0-test/latest.json")
        );
        assert_eq!(manifest_url("../evil"), None);
        assert_eq!(manifest_url("1.0.0/../x"), None);
        assert_eq!(manifest_url(""), None);
    }
}
