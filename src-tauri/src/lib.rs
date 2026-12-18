//! Tauri shell: forwards UI commands to the engine (ADR-0004).

use ai_disco_engine::EngineInfo;

#[tauri::command]
fn engine_info() -> EngineInfo {
    ai_disco_engine::info()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![engine_info])
        .run(tauri::generate_context!())
        .expect("error while running AI Disco");
}
