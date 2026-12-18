//! Tauri shell: forwards UI commands to the engine and pushes player state
//! to the UI (ADR-0004). No logic lives here.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ai_disco_engine::{Engine, EngineInfo, PlayerState, Track, Transition};
use tauri::{Emitter, Manager, State};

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
    engine.player.set_crossfade(secs);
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
            let engine = Engine::start();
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running AI Disco");
}
