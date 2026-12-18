//! Tauri shell: forwards UI commands to the engine and pushes player state
//! to the UI (ADR-0004). No logic lives here.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ai_disco_engine::images::{EventImage, ImageSettings, ImageUpdate};
use ai_disco_engine::lights::{builtin_profiles, LightConfig, Profile};
use ai_disco_engine::lightshow::LightStatus;
use ai_disco_engine::remote::{self, server::mime_for, AssetResolver, RemoteHandle};
use ai_disco_engine::requests::Wish;
use ai_disco_engine::settings::GuestSettings;
use ai_disco_engine::{Engine, EngineInfo, PlayerState, Track, Transition};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

/// The running phone-remote server, or why it is not running.
struct Remote(Mutex<Result<RemoteHandle, String>>);

type Eng<'a> = State<'a, Arc<Engine>>;

#[tauri::command]
fn engine_info() -> EngineInfo {
    ai_disco_engine::info()
}

#[tauri::command]
fn audio_error(engine: Eng) -> Option<String> {
    engine.output_error().map(str::to_owned)
}

#[tauri::command]
async fn library_scan(engine: Eng<'_>, dir: PathBuf) -> Result<Vec<Track>, String> {
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || engine.scan_library(&dir))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn library_get(engine: Eng) -> Vec<Track> {
    engine.library()
}

#[tauri::command]
fn playlist_set(engine: Eng, ids: Vec<String>) {
    let tracks = engine.tracks_by_id(&ids);
    engine.player.set_playlist(tracks);
}

#[tauri::command]
fn player_switch(engine: Eng, index: usize, transition: Transition) -> Result<(), String> {
    engine
        .player
        .switch_to(index, transition)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn player_next(engine: Eng, transition: Transition) -> Result<(), String> {
    engine.player.next(transition).map_err(|e| e.to_string())
}

#[tauri::command]
fn player_pause(engine: Eng, paused: bool) {
    engine.player.set_paused(paused);
}

#[tauri::command]
fn player_crossfade(engine: Eng, secs: f64) {
    engine.set_crossfade(secs);
}

#[tauri::command]
fn lights_config(engine: Eng) -> LightConfig {
    engine.lights.config()
}

#[tauri::command]
fn lights_set_config(engine: Eng, config: LightConfig) {
    engine.set_light_config(config);
}

#[tauri::command]
fn lights_profiles() -> Vec<Profile> {
    builtin_profiles()
}

#[tauri::command]
fn lights_serial_ports() -> Vec<String> {
    ai_disco_engine::lights::dmx::serial_ports()
}

#[tauri::command]
fn lights_status(engine: Eng) -> LightStatus {
    engine.lights.status()
}

#[tauri::command]
fn ai_key_set() -> bool {
    ai_disco_engine::secrets::anthropic_api_key().is_some()
}

#[tauri::command]
fn ai_set_key(key: String) -> Result<(), String> {
    ai_disco_engine::secrets::set_anthropic_api_key(&key)
}

#[tauri::command]
async fn ai_plan_playlist(
    engine: Eng<'_>,
    request: ai_disco_engine::ai::PlaylistRequest,
) -> Result<ai_disco_engine::ai::GeneratedPlaylist, String> {
    let engine = engine.inner().clone();
    engine
        .plan_playlist(&request)
        .await
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoteInfo {
    url: Option<String>,
    qr_svg: Option<String>,
    password_set: bool,
    error: Option<String>,
    /// Guest wishes page.
    guest_url: Option<String>,
    guest_qr_svg: Option<String>,
}

#[tauri::command]
fn remote_info(engine: Eng, remote: State<Remote>) -> RemoteInfo {
    let r = remote.0.lock().unwrap_or_else(|e| e.into_inner());
    match &*r {
        Ok(h) => {
            let url = remote::lan_url(h.addr.port());
            let guest_url = format!("{url}guest");
            RemoteInfo {
                qr_svg: Some(remote::qr_svg(&url)),
                url: Some(url),
                password_set: engine.remote_password_set(),
                error: None,
                guest_qr_svg: Some(remote::qr_svg(&guest_url)),
                guest_url: Some(guest_url),
            }
        }
        Err(e) => RemoteInfo {
            url: None,
            qr_svg: None,
            password_set: engine.remote_password_set(),
            error: Some(e.clone()),
            guest_url: None,
            guest_qr_svg: None,
        },
    }
}

#[tauri::command]
fn wishes_list(engine: Eng) -> Vec<Wish> {
    engine.wishes()
}

#[tauri::command]
fn wishes_approve(engine: Eng, id: u64) -> Result<(), String> {
    engine.approve_wish(id)
}

#[tauri::command]
fn wishes_reject(engine: Eng, id: u64) -> Result<(), String> {
    engine.reject_wish(id)
}

#[tauri::command]
fn guests_settings(engine: Eng) -> GuestSettings {
    engine.guest_settings()
}

#[tauri::command]
fn guests_set_settings(engine: Eng, settings: GuestSettings) {
    engine.set_guest_settings(settings)
}

#[tauri::command]
fn images_list(engine: Eng) -> Vec<EventImage> {
    engine.images()
}

/// Adds image files; returns the added images and one error per failed file.
#[tauri::command]
async fn images_add(
    engine: Eng<'_>,
    paths: Vec<PathBuf>,
) -> Result<(Vec<EventImage>, Vec<String>), String> {
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut added = Vec::new();
        let mut errors = Vec::new();
        for p in paths {
            match engine.add_image(&p) {
                Ok(i) => added.push(i),
                Err(e) => errors.push(format!(
                    "{}: {e}",
                    p.file_name().unwrap_or_default().to_string_lossy()
                )),
            }
        }
        (added, errors)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn images_update(engine: Eng, id: String, update: ImageUpdate) -> Result<EventImage, String> {
    engine.update_image(&id, update).map_err(|e| e.to_string())
}

#[tauri::command]
fn images_remove(engine: Eng, id: String) -> Result<(), String> {
    engine.remove_image(&id).map_err(|e| e.to_string())
}

/// The image file's bytes (the UI shows thumbnails from them).
#[tauri::command]
fn images_file(engine: Eng, id: String) -> Result<tauri::ipc::Response, String> {
    let (path, _) = engine.image_file(&id).ok_or("Unknown image.")?;
    std::fs::read(path)
        .map(tauri::ipc::Response::new)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn images_settings(engine: Eng) -> ImageSettings {
    engine.image_settings()
}

#[tauri::command]
fn images_set_settings(engine: Eng, settings: ImageSettings) {
    engine.set_image_settings(settings)
}

#[tauri::command]
fn remote_set_password(engine: Eng, password: String) -> Result<(), String> {
    engine.set_remote_password(&password)
}

/// Serves the built web UI to phones: from the app bundle in release builds,
/// from `dist/` on disk in debug builds (run `npm run build` once).
fn asset_resolver(app: &AppHandle) -> AssetResolver {
    let app = app.clone();
    Arc::new(move |path: &str| {
        if let Some(a) = app.asset_resolver().get(path.to_string()) {
            return Some((a.bytes, a.mime_type));
        }
        if cfg!(debug_assertions) {
            let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../dist")
                .join(path);
            return std::fs::read(file)
                .ok()
                .map(|b| (b, mime_for(path).to_string()));
        }
        None
    })
}

#[tauri::command]
fn player_state(engine: Eng) -> PlayerState {
    engine.player.state()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let settings = app
                .path()
                .app_config_dir()
                .ok()
                .map(|d| d.join("settings.json"));
            let engine = Engine::start(settings);
            let port = engine.settings().remote_port;
            let server = remote::start(engine.clone(), port, asset_resolver(app.handle()))
                .map_err(|e| format!("Phone remote could not start on port {port}: {e}"));
            app.manage(Remote(Mutex::new(server)));
            app.manage(engine.clone());
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                let _ = handle.emit("player-state", engine.player.state());
                std::thread::sleep(Duration::from_millis(250));
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            engine_info,
            audio_error,
            library_scan,
            library_get,
            playlist_set,
            player_switch,
            player_next,
            player_pause,
            player_crossfade,
            player_state,
            remote_info,
            remote_set_password,
            lights_config,
            lights_set_config,
            lights_profiles,
            lights_serial_ports,
            lights_status,
            ai_key_set,
            ai_set_key,
            ai_plan_playlist,
            wishes_list,
            wishes_approve,
            wishes_reject,
            guests_settings,
            guests_set_settings,
            images_list,
            images_add,
            images_update,
            images_remove,
            images_file,
            images_settings,
            images_set_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running AI Disco");
}
