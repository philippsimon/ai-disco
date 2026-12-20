//! YouTube windows (#183): the engine says which videos should be open
//! (`Engine::youtube_plan`), this module opens, steers and closes their
//! webview windows. A script injected into each window (`youtube_tap.js`)
//! taps the video's sound (and reads its subtitles) and sends it to the engine through the `ytap`
//! plugin, the only commands the YouTube pages may call
//! (`capabilities/youtube.json`).

use std::sync::Arc;
use std::time::Duration;

use ai_disco_engine::youtube::{Captions, TapChunk, TapMode, TapReport, VideoTarget};
use ai_disco_engine::Engine;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::utils::config::BackgroundThrottlingPolicy;
use tauri::{AppHandle, Manager, Runtime, State, WebviewUrl, WebviewWindowBuilder};

const TAP_JS: &str = include_str!("youtube_tap.js");
/// Every YouTube window's label starts with this.
const PREFIX: &str = "yt-";
/// How often the windows follow the engine.
const TICK: Duration = Duration::from_millis(150);

#[tauri::command]
fn chunk(engine: State<'_, Arc<Engine>>, chunk: TapChunk) {
    // The last block of a song starts its analysis: off the IPC thread.
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || engine.youtube_chunk(chunk));
}

#[tauri::command]
fn report(engine: State<'_, Arc<Engine>>, report: TapReport) {
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || engine.youtube_report(report));
}

#[tauri::command]
fn captions(engine: State<'_, Arc<Engine>>, captions: Captions) {
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || engine.youtube_captions(captions));
}

/// The commands the YouTube pages may call.
pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("ytap")
        .invoke_handler(tauri::generate_handler![chunk, report, captions])
        .build()
}

fn label(t: &VideoTarget) -> String {
    let kind = match t.mode {
        TapMode::Live => "live",
        TapMode::Prefetch => "pre",
    };
    format!("{PREFIX}{kind}-{}", t.video_id)
}

fn init_script(t: &VideoTarget) -> String {
    let cfg = serde_json::json!({
        "mode": t.mode,
        "videoId": t.video_id,
    });
    TAP_JS.replace("__AI_DISCO_YT__", &cfg.to_string())
}

fn apply_script(t: &VideoTarget) -> String {
    let target = serde_json::json!({
        "playing": t.playing,
        "at": t.at,
        "volume": t.volume,
        "speed": t.speed,
        "tone": t.tone,
    });
    format!("window.__aiDisco && window.__aiDisco.apply({target});")
}

fn open(app: &AppHandle, t: &VideoTarget) -> Result<(), String> {
    let url: tauri::Url = t.url.parse().map_err(|e| format!("{e}"))?;
    let builder = WebviewWindowBuilder::new(app, label(t), WebviewUrl::External(url))
        .title("AI Disco – YouTube")
        .inner_size(640.0, 400.0)
        .visible(t.visible)
        .focused(false)
        .skip_taskbar(t.mode == TapMode::Prefetch)
        .background_throttling(BackgroundThrottlingPolicy::Disabled)
        .initialization_script(init_script(t));
    builder.build().map_err(|e| e.to_string())?;
    Ok(())
}

/// Label of the sign-in window (not `yt-`: it is no video window and may
/// call no commands).
const SIGN_IN: &str = "youtube-sign-in";
/// Google refuses sign-ins from browsers it does not know; the sign-in
/// window presents itself as a current desktop Chrome.
const SIGN_IN_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
    (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36";

/// Opens a window to sign in to YouTube (#223). The video windows share
/// its cookies, so a YouTube Premium account plays without ads. The window
/// closes once YouTube's page is reached after the sign-in.
pub fn sign_in(app: &AppHandle, engine: Arc<Engine>) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(SIGN_IN) {
        let _ = w.set_focus();
        return Ok(());
    }
    let url: tauri::Url = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2F"
        .parse()
        .map_err(|e| format!("{e}"))?;
    let handle = app.clone();
    WebviewWindowBuilder::new(app, SIGN_IN, WebviewUrl::External(url))
        .title("AI Disco – YouTube")
        .inner_size(480.0, 680.0)
        .user_agent(SIGN_IN_AGENT)
        .on_navigation(move |u| {
            if u.host_str() == Some("www.youtube.com") {
                engine.youtube_set_signed_in(true);
                let handle = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(800));
                    if let Some(w) = handle.get_webview_window(SIGN_IN) {
                        let _ = w.close();
                    }
                });
            }
            true
        })
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Signs out of YouTube in a hidden window that closes again.
pub fn sign_out(app: &AppHandle, engine: Arc<Engine>) -> Result<(), String> {
    const LABEL: &str = "youtube-sign-out";
    let url: tauri::Url = "https://www.youtube.com/logout"
        .parse()
        .map_err(|e| format!("{e}"))?;
    if app.get_webview_window(LABEL).is_none() {
        WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(url))
            .visible(false)
            .build()
            .map_err(|e| e.to_string())?;
    }
    engine.youtube_set_signed_in(false);
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(6));
        if let Some(w) = handle.get_webview_window(LABEL) {
            let _ = w.close();
        }
    });
    Ok(())
}

/// Keeps the YouTube windows in step with the engine, in the background.
pub fn spawn(app: AppHandle, engine: Arc<Engine>) {
    std::thread::Builder::new()
        .name("youtube-windows".into())
        .spawn(move || loop {
            sync(&app, &engine);
            std::thread::sleep(TICK);
        })
        .expect("spawn youtube windows");
}

fn sync(app: &AppHandle, engine: &Engine) {
    let plan = engine.youtube_plan();
    let wanted: Vec<(String, &VideoTarget)> = plan.windows.iter().map(|t| (label(t), t)).collect();
    for (l, w) in app.webview_windows() {
        if l.starts_with(PREFIX) && wanted.iter().all(|(x, _)| *x != l) {
            let _ = w.destroy();
        }
    }
    for (l, t) in wanted {
        match app.get_webview_window(&l) {
            None => {
                if let Err(e) = open(app, t) {
                    tracing::warn!("cannot open YouTube window: {e}");
                }
            }
            Some(w) => {
                if w.is_visible().is_ok_and(|v| v != t.visible) {
                    let _ = if t.visible { w.show() } else { w.hide() };
                }
                let _ = w.eval(apply_script(t));
            }
        }
    }
}
