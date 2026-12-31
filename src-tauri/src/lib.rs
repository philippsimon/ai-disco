//! Tauri shell: forwards UI commands to the engine and pushes player state
//! to the UI (ADR-0004). No logic lives here.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ai_disco_engine::control::{Action, ControlSettings, MidiStatus};
use ai_disco_engine::floor::FloorView;
use ai_disco_engine::history::{EventSummary, HistorySettings, PlayRecord};
use ai_disco_engine::images::{EventImage, ImageSettings, ImageUpdate};
use ai_disco_engine::lights::{builtin_profiles, LightConfig, Profile};
use ai_disco_engine::lightshow::LightStatus;
use ai_disco_engine::llm::Provider;
use ai_disco_engine::mood::{Mood, MoodSample};
use ai_disco_engine::playlists::{EventTemplate, LoadedPlaylist, PlaylistSummary, TemplateSummary};
use ai_disco_engine::remote::{self, server::mime_for, AssetResolver, RemoteHandle};
use ai_disco_engine::replan::{Proposal, ReplanSettings, ReplanView};
use ai_disco_engine::requests::Wish;
use ai_disco_engine::rules::ContentRules;
use ai_disco_engine::settings::{AiSettings, AudioSettings, GuestSettings, MoodSettings};
use ai_disco_engine::timeline::{PlannedEvening, Timeline, TimelineView};
use ai_disco_engine::video::VideoSettings;
use ai_disco_engine::votes::{DjFeedback, VoteSettings};
use ai_disco_engine::{Engine, EngineInfo, PlayerState, Track, Transition};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

mod updater;
mod youtube;

/// The running phone-remote server, or why it is not running.
struct Remote(Mutex<Result<RemoteHandle, String>>);

type Eng<'a> = State<'a, Arc<Engine>>;

#[tauri::command(async)]
fn engine_info() -> EngineInfo {
    ai_disco_engine::info()
}

#[tauri::command(async)]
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

/// Demo mode: generated songs in the app data folder and a virtual rig.
#[tauri::command]
async fn demo_start(
    app: AppHandle,
    engine: Eng<'_>,
) -> Result<ai_disco_engine::demo::DemoInfo, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("demo-songs");
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || engine.start_demo(&dir))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn updates_settings(engine: Eng) -> ai_disco_engine::updates::UpdateSettings {
    engine.update_settings_get()
}

#[tauri::command(async)]
fn updates_set_settings(engine: Eng, settings: ai_disco_engine::updates::UpdateSettings) {
    engine.set_update_settings(settings);
}

#[tauri::command]
async fn updates_check(
    engine: Eng<'_>,
) -> Result<Option<ai_disco_engine::updates::UpdateInfo>, String> {
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || engine.check_for_update())
        .await
        .map_err(|e| e.to_string())?
}

/// Opens a release page of this project in the browser (no other URLs).
#[tauri::command(async)]
fn updates_open(app: AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    if !url.starts_with("https://github.com/philippsimon/ai-disco/releases/") {
        return Err("not a release page".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

/// Find links for a guest wish that is not in the library (ADR-0009).
#[tauri::command]
async fn wish_find_links(
    engine: Eng<'_>,
    text: String,
    lang: String,
    video_id: Option<String>,
) -> Result<ai_disco_engine::findsong::FindLinks, String> {
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        engine.find_song_links(&text, &lang, video_id.as_deref())
    })
    .await
    .map_err(|e| e.to_string())
}

/// Whether a YouTube Data API key is set for guest song search.
#[tauri::command(async)]
fn youtube_key_status(engine: Eng) -> bool {
    engine.youtube_search_ready()
}

/// Saves the YouTube Data API key in the OS keychain (empty deletes it).
#[tauri::command(async)]
fn youtube_key_set(key: String) -> Result<(), String> {
    ai_disco_engine::secrets::set_youtube_api_key(&key)
}

/// Opens one of the find links in the browser (known hosts only).
#[tauri::command(async)]
fn wish_open_link(app: AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    if !ai_disco_engine::findsong::allowed(&url) {
        return Err("not a song link".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn library_status(engine: Eng) -> ai_disco_engine::catalog::LibraryStatus {
    engine.library_status()
}

#[tauri::command]
async fn library_set_settings(
    engine: Eng<'_>,
    settings: ai_disco_engine::catalog::LibrarySettings,
) -> Result<(), String> {
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || engine.set_library_settings(settings))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn library_get(engine: Eng) -> Vec<Track> {
    engine.library()
}

/// Splits a library song again with another stem model (#291).
#[tauri::command(async)]
fn stems_request(
    engine: Eng,
    track_id: String,
    model: ai_disco_engine::stems::models::ModelId,
) -> Result<(), String> {
    engine.request_stems(&track_id, model)
}

/// Stem model and tempo per library song, for the library tab (#291).
#[tauri::command(async)]
fn library_songs(
    engine: Eng,
) -> std::collections::HashMap<String, ai_disco_engine::libview::LibrarySong> {
    engine.library_songs()
}

#[tauri::command(async)]
fn playlist_set(engine: Eng, ids: Vec<String>) {
    let tracks = engine.tracks_by_id(&ids);
    engine.player.set_playlist(tracks);
}

#[tauri::command(async)]
fn player_switch(engine: Eng, index: usize, transition: Transition) -> Result<(), String> {
    engine
        .player
        .switch_to(index, transition)
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn player_next(engine: Eng, transition: Transition) -> Result<(), String> {
    engine.player.next(transition).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn player_pause(engine: Eng, paused: bool) {
    engine.player.set_paused(paused);
}

#[tauri::command(async)]
fn song_set_cues(engine: Eng, track_id: String, cue_in: Option<f64>, cue_out: Option<f64>) {
    engine.set_cue_points(&track_id, cue_in, cue_out);
}

#[tauri::command(async)]
fn player_set_hold(engine: Eng, track_id: String, hold: Option<ai_disco_engine::player::Hold>) {
    engine.set_hold(&track_id, hold);
}

#[tauri::command(async)]
fn player_continue(engine: Eng) {
    engine.continue_hold();
}

#[tauri::command(async)]
fn player_crossfade(engine: Eng, secs: f64) {
    engine.set_crossfade(secs);
}

#[tauri::command(async)]
fn lights_config(engine: Eng) -> LightConfig {
    engine.lights.config()
}

#[tauri::command(async)]
fn lights_set_config(engine: Eng, config: LightConfig) {
    engine.inner().set_light_config(config);
}

/// Ids of the rig templates (names come from the UI texts).
#[tauri::command(async)]
fn lights_templates() -> Vec<&'static str> {
    ai_disco_engine::lights::templates::templates()
        .into_iter()
        .map(|t| t.id)
        .collect()
}

/// The config with a rig template's fixtures and groups added.
#[tauri::command(async)]
fn lights_add_template(mut config: LightConfig, id: String) -> Result<LightConfig, String> {
    let t = ai_disco_engine::lights::templates::templates()
        .into_iter()
        .find(|t| t.id == id)
        .ok_or_else(|| format!("unknown template {id}"))?;
    ai_disco_engine::lights::templates::add_to(&t, &mut config.patch, &mut config.groups);
    Ok(config)
}

/// Hue Bridges on the LAN (IP addresses).
#[tauri::command]
async fn hue_discover() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        ai_disco_engine::lights::hue::discover().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Pairs with the bridge (link button pressed) and keeps the keys in the keychain.
#[tauri::command]
async fn hue_pair(bridge: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let keys = ai_disco_engine::lights::hue::Bridge::new(&bridge)
            .and_then(|b| b.pair())
            .map_err(|e| e.to_string())?;
        ai_disco_engine::secrets::set_hue_keys(&keys)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Whether a bridge is paired.
#[tauri::command(async)]
fn hue_paired() -> bool {
    ai_disco_engine::secrets::hue_keys().is_some()
}

/// Entertainment areas of the paired bridge.
#[tauri::command]
async fn hue_areas(bridge: String) -> Result<Vec<ai_disco_engine::lights::hue::HueArea>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let keys = ai_disco_engine::secrets::hue_keys().ok_or("pair the Hue Bridge first")?;
        ai_disco_engine::lights::hue::Bridge::new(&bridge)
            .and_then(|b| b.areas(&keys))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Lamps, rooms and zones of the paired bridge.
#[tauri::command]
async fn hue_inventory(
    bridge: String,
) -> Result<ai_disco_engine::lights::hue_lamps::HueInventory, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let keys = ai_disco_engine::secrets::hue_keys().ok_or("pair the Hue Bridge first")?;
        ai_disco_engine::lights::hue::Bridge::new(&bridge)
            .and_then(|b| b.inventory(&keys))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Makes or updates the app's entertainment area for the picked lamps;
/// returns the area id and its channels.
#[tauri::command]
async fn hue_apply(
    bridge: String,
    area: String,
    lamps: Vec<ai_disco_engine::lights::hue_lamps::HueLamp>,
) -> Result<(String, Vec<ai_disco_engine::lights::hue::HueChannel>), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let keys = ai_disco_engine::secrets::hue_keys().ok_or("pair the Hue Bridge first")?;
        ai_disco_engine::lights::hue::Bridge::new(&bridge)
            .and_then(|b| b.apply_lamps(&keys, &area, &lamps))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Aims a moving head by hand while the DJ calibrates a target; `None` ends it.
#[tauri::command(async)]
fn lights_focus(engine: Eng, focus: Option<ai_disco_engine::lights::targets::Focus>) {
    engine.lights.set_focus(focus);
}

/// Triggers a live light effect, snapped to the beat.
#[tauri::command(async)]
fn lights_live(engine: Eng, fx: ai_disco_engine::lights::live::LiveFx) {
    engine.lights.live(fx);
}

#[tauri::command(async)]
fn control_settings(engine: Eng) -> ControlSettings {
    engine.control_settings()
}

#[tauri::command(async)]
fn control_set_settings(engine: Eng, settings: ControlSettings) {
    engine.inner().set_control_settings(settings);
}

/// Runs a live-control action (keyboard shortcut or button).
#[tauri::command(async)]
fn control_run(engine: Eng, action: Action, value: Option<f32>) {
    engine.inner().control(&action, value.unwrap_or(1.0));
}

#[tauri::command(async)]
fn midi_status(engine: Eng) -> MidiStatus {
    engine.midi_status()
}

/// Learns the next MIDI control for a binding; `None` stops learning.
#[tauri::command(async)]
fn midi_learn(engine: Eng, index: Option<usize>) {
    engine.midi_learn(index);
}

/// Connects controllers plugged in after the start.
#[tauri::command(async)]
fn midi_rescan(engine: Eng) {
    engine.inner().start_midi();
}

#[tauri::command(async)]
fn lights_profiles() -> Vec<Profile> {
    builtin_profiles()
}

#[tauri::command(async)]
fn scene_info(engine: Eng, track_id: String) -> Result<ai_disco_engine::scenes::SceneInfo, String> {
    engine
        .inner()
        .scene_info(&track_id)
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn scene_preview(
    engine: Eng,
    track_id: String,
    time: f64,
    look: Option<String>,
) -> Result<ai_disco_engine::scenes::PreviewFrame, String> {
    engine
        .scene_preview(&track_id, time, look.as_deref().unwrap_or_default())
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn scene_plan(engine: Eng, track_id: String) -> Result<(), String> {
    engine
        .inner()
        .scene_plan(&track_id)
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn scene_revise(engine: Eng, track_id: String, request: String) -> Result<(), String> {
    engine
        .inner()
        .scene_revise(&track_id, &request)
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn scene_adapt(engine: Eng, track_id: String) -> Result<(), String> {
    engine
        .inner()
        .scene_adapt(&track_id)
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn scene_approve(engine: Eng, track_id: String, approved: bool) -> Result<(), String> {
    engine
        .scene_approve(&track_id, approved)
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn scenes_to_adapt(engine: Eng) -> Vec<Track> {
    engine.scenes_to_adapt()
}

#[tauri::command(async)]
fn prepare_event(engine: Eng) -> bool {
    engine.prepare_event()
}

#[tauri::command(async)]
fn prepare_report(engine: Eng) -> ai_disco_engine::prepare::PrepareReport {
    engine.prepare_report()
}

#[tauri::command(async)]
fn lights_identify(engine: Eng, index: Option<usize>) {
    engine.identify_fixture(index);
}

/// Channel test: one channel of a fixture at a DMX value for a few seconds
/// (sliders call it on every move); `None` ends it.
#[tauri::command(async)]
fn lights_test_channel(engine: Eng, index: Option<usize>, channel: usize, value: u8) {
    engine
        .lights
        .test_channel(index.map(|i| (i, channel, value)), Duration::from_secs(10));
}

/// RDM: found devices, the auto-patch plan and errors.
#[tauri::command(async)]
fn lights_rdm_status(engine: Eng) -> ai_disco_engine::lights::rdm::RdmState {
    engine.lights.rdm_status()
}

/// RDM: searches the DMX line for fixtures (the show pauses briefly).
#[tauri::command(async)]
fn lights_rdm_scan(engine: Eng) {
    engine
        .lights
        .rdm_queue(ai_disco_engine::lights::rdm::Job::Scan);
}

/// RDM: flashes a found fixture, or stops flashing it.
#[tauri::command(async)]
fn lights_rdm_identify(engine: Eng, universe: u16, uid: String, on: bool) -> Result<(), String> {
    let uid = uid.parse()?;
    engine
        .lights
        .rdm_queue(ai_disco_engine::lights::rdm::Job::Identify(
            universe, uid, on,
        ));
    Ok(())
}

/// RDM auto-patch: moves clashing fixtures and adds all found ones.
#[tauri::command(async)]
fn lights_rdm_apply(engine: Eng) {
    engine.inner().rdm_apply();
}

#[tauri::command(async)]
fn songs_dir(engine: Eng) -> Option<String> {
    engine.songs_dir()
}

/// Reads an Open Fixture Library JSON file: one fixture type per mode.
#[tauri::command(async)]
fn lights_import_ofl(path: PathBuf) -> Result<Vec<Profile>, String> {
    let json = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    ai_disco_engine::lights::ofl::parse(&json)
}

#[tauri::command(async)]
fn lights_serial_ports() -> Vec<String> {
    ai_disco_engine::lights::dmx::serial_ports()
}

#[tauri::command(async)]
fn lights_audio_inputs() -> Vec<String> {
    ai_disco_engine::linein::devices()
}

#[tauri::command(async)]
fn lights_status(engine: Eng) -> LightStatus {
    engine.lights.status()
}

/// Whether the selected AI provider is ready (has its key, or needs none).
#[tauri::command(async)]
fn ai_key_set(engine: Eng) -> bool {
    engine.llm().is_ok()
}

/// Saves an API key in the OS keychain (default: the selected provider).
#[tauri::command(async)]
fn ai_set_key(engine: Eng, key: String, provider: Option<Provider>) -> Result<(), String> {
    let p = provider.unwrap_or(engine.settings().ai.provider);
    ai_disco_engine::secrets::set_api_key(p, &key)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AiStatus {
    settings: AiSettings,
    /// Providers with a stored or environment API key.
    keys: Vec<Provider>,
    /// Ready to plan with the selected provider.
    ready: bool,
}

#[tauri::command(async)]
fn ai_status(engine: Eng) -> AiStatus {
    let keys = [Provider::Claude, Provider::Gemini]
        .into_iter()
        .filter(|p| ai_disco_engine::secrets::api_key(*p).is_some())
        .collect();
    AiStatus {
        settings: engine.settings().ai,
        keys,
        ready: engine.llm().is_ok(),
    }
}

#[tauri::command(async)]
fn ai_set_settings(engine: Eng, settings: AiSettings) {
    engine.set_ai_settings(settings);
}

/// Models installed in a local Ollama.
#[tauri::command]
async fn ai_ollama_models(url: String) -> Result<Vec<String>, String> {
    ai_disco_engine::llm::ollama_models(&url)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn votes_feedback(engine: Eng) -> DjFeedback {
    engine.dj_feedback()
}

#[tauri::command(async)]
fn votes_settings(engine: Eng) -> VoteSettings {
    engine.vote_settings()
}

#[tauri::command(async)]
fn votes_set_settings(engine: Eng, settings: VoteSettings) {
    engine.set_vote_settings(settings);
}

#[tauri::command(async)]
fn history_settings(engine: Eng) -> HistorySettings {
    engine.history_settings()
}

#[tauri::command(async)]
fn history_set_settings(engine: Eng, settings: HistorySettings) {
    engine.set_history_settings(settings);
}

#[tauri::command(async)]
fn history_events(engine: Eng) -> Vec<EventSummary> {
    engine.history_events()
}

#[tauri::command(async)]
fn history_event(engine: Eng, id: String) -> Vec<PlayRecord> {
    engine.history_event(&id)
}

#[tauri::command(async)]
fn history_export(engine: Eng, id: String, path: PathBuf) -> Result<(), String> {
    engine.export_history(&id, &path)
}

#[tauri::command(async)]
fn playlists_list(engine: Eng) -> Vec<PlaylistSummary> {
    engine.saved_playlists()
}

#[tauri::command(async)]
fn playlists_save(engine: Eng, name: String, ids: Vec<String>) -> Result<PlaylistSummary, String> {
    engine.save_playlist(&name, &ids).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn playlists_load(engine: Eng, id: String) -> Result<LoadedPlaylist, String> {
    engine.load_playlist(&id).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn playlists_delete(engine: Eng, id: String) -> Result<(), String> {
    engine.delete_playlist(&id).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn playlists_export_m3u(engine: Eng, ids: Vec<String>, path: PathBuf) -> Result<(), String> {
    engine.export_m3u(&ids, &path).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn playlists_import_m3u(engine: Eng, path: PathBuf) -> Result<LoadedPlaylist, String> {
    engine.import_m3u(&path).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn templates_list(engine: Eng) -> Vec<TemplateSummary> {
    engine.event_templates()
}

#[tauri::command(async)]
fn templates_save(engine: Eng, name: String) -> Result<TemplateSummary, String> {
    engine.save_template(&name).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn templates_apply(engine: Eng, id: String) -> Result<EventTemplate, String> {
    engine.apply_template(&id).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn templates_delete(engine: Eng, id: String) -> Result<(), String> {
    engine.delete_template(&id).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn timeline_get(engine: Eng) -> TimelineView {
    engine.timeline()
}

#[tauri::command(async)]
fn timeline_set(engine: Eng, timeline: Timeline) {
    engine.set_timeline(timeline);
}

#[tauri::command]
async fn timeline_plan(engine: Eng<'_>, language: String) -> Result<PlannedEvening, String> {
    let engine = engine.inner().clone();
    engine
        .plan_evening(&language)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn timeline_use(engine: Eng, phases: Vec<Vec<String>>) {
    engine.use_evening(phases);
}

#[tauri::command(async)]
fn timeline_start_phase(engine: Eng, phase: usize) -> Result<(), String> {
    engine.start_phase(phase)
}

#[tauri::command(async)]
fn timeline_tick(engine: Eng, minutes: u32) -> Option<usize> {
    engine.timeline_tick(minutes)
}

#[tauri::command(async)]
fn replan_view(engine: Eng) -> ReplanView {
    engine.replan_view()
}

#[tauri::command(async)]
fn replan_set_settings(engine: Eng, settings: ReplanSettings) {
    engine.set_replan_settings(settings);
}

#[tauri::command(async)]
fn replan_lock(engine: Eng, track_id: String, locked: bool) {
    engine.set_locked(&track_id, locked);
}

#[tauri::command]
async fn replan_now(engine: Eng<'_>) -> Result<Proposal, String> {
    let engine = engine.inner().clone();
    engine.replan(false).await.map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn replan_apply(engine: Eng) -> Result<(), String> {
    engine.apply_replan()
}

#[tauri::command(async)]
fn replan_dismiss(engine: Eng) {
    engine.dismiss_replan();
}

#[tauri::command(async)]
fn rules_get(engine: Eng) -> ContentRules {
    engine.rules()
}

#[tauri::command(async)]
fn rules_set(engine: Eng, rules: ContentRules) {
    engine.set_rules(rules);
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
    /// mDNS address, e.g. `http://ai-disco.local:8787/`.
    local_url: Option<String>,
}

#[tauri::command(async)]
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
                local_url: h.mdns.as_ref().map(|_| remote::mdns_url(h.addr.port())),
            }
        }
        Err(e) => RemoteInfo {
            url: None,
            qr_svg: None,
            password_set: engine.remote_password_set(),
            error: Some(e.clone()),
            guest_url: None,
            guest_qr_svg: None,
            local_url: None,
        },
    }
}

#[tauri::command(async)]
fn wishes_list(engine: Eng) -> Vec<Wish> {
    engine.wishes()
}

#[tauri::command(async)]
fn wishes_approve(engine: Eng, id: u64) -> Result<(), String> {
    engine.approve_wish(id)
}

/// VJ loops in the visuals folder.
#[tauri::command(async)]
fn video_loops(engine: Eng) -> Vec<ai_disco_engine::vj::LoopClip> {
    engine.vj_loops().as_ref().clone()
}

#[tauri::command(async)]
fn karaoke_vocals_off(engine: Eng) -> bool {
    engine.vocals_off()
}

#[tauri::command(async)]
fn karaoke_set_vocals_off(engine: Eng, off: bool) {
    engine.set_vocals_off(off)
}

#[tauri::command(async)]
fn wishes_dedication(engine: Eng, id: u64, show: bool) -> Result<(), String> {
    engine.decide_dedication(id, show)
}

#[tauri::command(async)]
fn wishes_reject(engine: Eng, id: u64) -> Result<(), String> {
    engine.reject_wish(id)
}

#[tauri::command(async)]
fn guests_settings(engine: Eng) -> GuestSettings {
    engine.guest_settings()
}

#[tauri::command(async)]
fn guests_set_settings(engine: Eng, settings: GuestSettings) {
    engine.set_guest_settings(settings)
}

#[tauri::command(async)]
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

#[tauri::command(async)]
fn images_update(engine: Eng, id: String, update: ImageUpdate) -> Result<EventImage, String> {
    engine.update_image(&id, update).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn images_remove(engine: Eng, id: String) -> Result<(), String> {
    engine.remove_image(&id).map_err(|e| e.to_string())
}

/// The image file's bytes (the UI shows thumbnails from them).
#[tauri::command(async)]
fn images_file(engine: Eng, id: String) -> Result<tauri::ipc::Response, String> {
    let (path, _) = engine.image_file(&id).ok_or("Unknown image.")?;
    std::fs::read(path)
        .map(tauri::ipc::Response::new)
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn images_settings(engine: Eng) -> ImageSettings {
    engine.image_settings()
}

#[tauri::command(async)]
fn images_set_settings(engine: Eng, settings: ImageSettings) {
    engine.set_image_settings(settings)
}

#[tauri::command(async)]
fn audio_settings(engine: Eng) -> AudioSettings {
    engine.audio_settings()
}

#[tauri::command(async)]
fn audio_status(engine: Eng) -> ai_disco_engine::engine::AudioStatus {
    engine.audio_status()
}

#[tauri::command(async)]
fn mc_settings(engine: Eng) -> ai_disco_engine::announce::McSettings {
    engine.mc_settings()
}

#[tauri::command(async)]
fn mc_set_settings(engine: Eng, settings: ai_disco_engine::announce::McSettings) {
    engine.set_mc_settings(settings)
}

#[tauri::command(async)]
fn mc_status(engine: Eng) -> ai_disco_engine::announce::McStatus {
    engine.mc_status()
}

#[tauri::command(async)]
fn mc_start(engine: Eng, text: String) {
    engine.announce_start(&text)
}

#[tauri::command(async)]
fn mc_end(engine: Eng, id: Option<String>) {
    engine.announce_end(id.as_deref())
}

#[tauri::command]
async fn mc_write(engine: Eng<'_>, what: String, language: String) -> Result<String, String> {
    engine.write_announcement(&what, &language).await
}

/// Both deck lanes of the waveform display (#180).
#[tauri::command(async)]
fn wave_decks(engine: Eng) -> ai_disco_engine::analyzer::WaveDecks {
    engine.wave_decks()
}

/// Waveform and beats of a song from point `from` on.
#[tauri::command(async)]
fn waveform(
    engine: Eng,
    track_id: String,
    from: usize,
) -> Option<ai_disco_engine::analyzer::WaveView> {
    engine.waveform(&track_id, from)
}

#[tauri::command(async)]
fn wave_settings(engine: Eng) -> ai_disco_engine::waveform::WaveSettings {
    engine.wave_settings()
}

#[tauri::command(async)]
fn wave_set_settings(engine: Eng, settings: ai_disco_engine::waveform::WaveSettings) {
    engine.set_wave_settings(settings);
}

#[tauri::command(async)]
fn cue_devices(engine: Eng) -> Vec<String> {
    engine.cue_devices()
}

#[tauri::command(async)]
fn cue_settings(engine: Eng) -> ai_disco_engine::cue::CueSettings {
    engine.cue_settings()
}

#[tauri::command(async)]
fn cue_set_settings(engine: Eng, settings: ai_disco_engine::cue::CueSettings) {
    engine.set_cue_settings(settings)
}

#[tauri::command(async)]
fn cue_play(engine: Eng, track_id: String, from: Option<f64>) -> Result<(), String> {
    engine.cue_play(&track_id, from).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn cue_stop(engine: Eng) {
    engine.cue_stop()
}

#[tauri::command(async)]
fn cue_seek(engine: Eng, secs: f64) {
    engine.cue_seek(secs)
}

#[tauri::command(async)]
fn cue_parts(engine: Eng, track_id: String) -> Option<ai_disco_engine::cue::CueParts> {
    engine.cue_parts(&track_id)
}

#[tauri::command(async)]
fn cue_status(engine: Eng) -> ai_disco_engine::cue::CueStatus {
    engine.cue_status()
}

#[tauri::command(async)]
fn deck_settings(engine: Eng) -> ai_disco_engine::decks::DeckSettings {
    engine.deck_settings()
}

#[tauri::command(async)]
fn deck_set_settings(engine: Eng, settings: ai_disco_engine::decks::DeckSettings) {
    engine.set_deck_settings(settings)
}

#[tauri::command(async)]
fn deck_tempo(engine: Eng, track_id: String, pct: f64) -> Result<(), String> {
    engine
        .deck_tempo(&track_id, pct)
        .map_err(|e| e.code().to_string())
}

#[tauri::command(async)]
fn deck_trim(engine: Eng, track_id: String, db: f32) {
    engine.deck_trim(&track_id, db)
}

#[tauri::command(async)]
fn deck_strip(engine: Eng, track_id: String, strip: ai_disco_engine::strip::StripParams) {
    engine.deck_strip(&track_id, strip)
}

/// Filter type of deck `lane` (0 = A, 1 = B): stem filter or low/high-pass (#295).
#[tauri::command(async)]
fn deck_filter_type(engine: Eng, lane: usize, stem: bool) {
    engine.deck_filter_type(lane, stem)
}

#[tauri::command(async)]
fn deck_cue_point(engine: Eng, track_id: String) -> Result<(), String> {
    engine
        .deck_cue_point(&track_id)
        .map_err(|e| e.code().to_string())
}

#[tauri::command(async)]
fn deck_hot_cue(engine: Eng, track_id: String, n: usize) -> Result<(), String> {
    engine
        .deck_hot_cue(&track_id, n)
        .map_err(|e| e.code().to_string())
}

/// Mutes or unmutes a stem of a song's deck (#244).
#[tauri::command(async)]
fn deck_stem(
    engine: Eng,
    track_id: String,
    stem: ai_disco_engine::stems::Stem,
    on: bool,
) -> Result<(), String> {
    engine
        .deck_stem(&track_id, stem, on)
        .map_err(|e| e.code().to_string())
}

#[tauri::command(async)]
fn stem_settings(engine: Eng) -> ai_disco_engine::stems::StemSettings {
    engine.stem_settings()
}

#[tauri::command(async)]
fn stem_set_settings(engine: Eng, settings: ai_disco_engine::stems::StemSettings) {
    engine.set_stem_settings(settings)
}

#[tauri::command(async)]
fn stem_status(engine: Eng) -> ai_disco_engine::stems::StemStatus {
    engine.stem_status()
}

/// Compares the speed of stem models with one song (#319).
#[tauri::command(async)]
fn stem_benchmark_start(
    engine: Eng,
    track_id: String,
    models: Vec<ai_disco_engine::stems::models::ModelId>,
) -> Result<(), String> {
    engine.start_stem_benchmark(&track_id, &models)
}

#[tauri::command(async)]
fn stem_benchmark_stop(engine: Eng) {
    engine.stop_stem_benchmark()
}

/// The running or the last stem benchmark.
#[tauri::command(async)]
fn stem_benchmark(engine: Eng) -> Option<ai_disco_engine::stems::benchmark::Benchmark> {
    engine.stem_benchmark()
}

#[tauri::command(async)]
fn mixer_status(engine: Eng) -> ai_disco_engine::decks::MixerStatus {
    engine.mixer_status()
}

#[tauri::command(async)]
fn mixer_main_volume(engine: Eng, db: f32) {
    engine.set_main_volume(db)
}

#[tauri::command(async)]
fn mixer_phones_volume(engine: Eng, db: f64) {
    engine.set_phones_volume(db)
}

#[tauri::command(async)]
fn mixer_master_cue(engine: Eng, on: bool) -> Result<(), String> {
    engine.master_cue(on).map_err(|e| e.code().to_string())
}

#[tauri::command(async)]
fn deck_sync(engine: Eng, track_id: String, on: bool) -> Result<(), String> {
    engine
        .deck_sync(&track_id, on)
        .map_err(|e| e.code().to_string())
}

#[tauri::command(async)]
fn deck_play(engine: Eng, track_id: String, play: bool) -> Result<(), String> {
    engine
        .deck_play(&track_id, play)
        .map_err(|e| e.code().to_string())
}

#[tauri::command(async)]
fn deck_cue(engine: Eng, track_id: String, on: bool) -> Result<(), String> {
    engine
        .deck_cue(&track_id, on)
        .map_err(|e| e.code().to_string())
}

#[tauri::command(async)]
fn deck_crossfade(engine: Eng, track_id: String, amount: f64) -> Result<(), String> {
    engine
        .deck_crossfade(&track_id, amount)
        .map_err(|e| e.code().to_string())
}

#[tauri::command(async)]
fn deck_load_next(engine: Eng) -> Result<(), String> {
    engine.deck_load_next().map_err(|e| e.code().to_string())
}

#[tauri::command(async)]
fn mic_settings(engine: Eng) -> ai_disco_engine::mic::MicSettings {
    engine.mic_settings()
}

#[tauri::command(async)]
fn mic_set_settings(engine: Eng, settings: ai_disco_engine::mic::MicSettings) {
    engine.set_mic_settings(settings)
}

#[tauri::command(async)]
fn mic_talk(engine: Eng, on: bool) {
    engine.set_talking(on)
}

#[tauri::command(async)]
fn mic_status(engine: Eng) -> ai_disco_engine::mic::MicStatus {
    engine.mic_status()
}

#[tauri::command(async)]
fn audio_record(engine: Eng, on: bool) -> Result<Option<String>, String> {
    engine
        .set_recording(on)
        .map(|p| p.map(|p| p.display().to_string()))
}

#[tauri::command(async)]
fn audio_set_settings(engine: Eng, settings: AudioSettings) {
    engine.set_audio_settings(settings)
}

#[tauri::command(async)]
fn video_settings(engine: Eng) -> VideoSettings {
    engine.video_settings()
}

#[tauri::command(async)]
fn video_set_settings(engine: Eng, settings: VideoSettings) {
    engine.set_video_settings(settings)
}

#[tauri::command(async)]
fn video_new_key(engine: Eng) -> String {
    engine.new_video_key()
}

/// Port of the local screen server (for windows on this computer).
#[tauri::command(async)]
fn video_local_port(remote: State<Remote>) -> Option<u16> {
    let r = remote.0.lock().unwrap_or_else(|e| e.into_inner());
    r.as_ref().ok().map(|h| h.addr.port())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MonitorInfo {
    index: usize,
    name: String,
    width: u32,
    height: u32,
    primary: bool,
}

#[tauri::command(async)]
fn video_monitors(app: AppHandle) -> Result<Vec<MonitorInfo>, String> {
    let primary = app.primary_monitor().ok().flatten().map(|m| *m.position());
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    Ok(monitors
        .iter()
        .enumerate()
        .map(|(index, m)| MonitorInfo {
            index,
            name: m
                .name()
                .cloned()
                .unwrap_or_else(|| format!("Monitor {}", index + 1)),
            width: m.size().width,
            height: m.size().height,
            primary: Some(*m.position()) == primary,
        })
        .collect())
}

/// Opens a screen URL fullscreen on a monitor (replacing what was there).
/// Works for this computer's screens and for screens of another AI Disco.
#[tauri::command(async)]
fn video_open(app: AppHandle, url: String, monitor: usize) -> Result<(), String> {
    let parsed: tauri::Url = url.parse().map_err(|e| format!("Bad screen URL: {e}"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Screen URLs start with http://".into());
    }
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    let m = monitors.get(monitor).ok_or("Unknown monitor.")?;
    let label = format!("screen-{monitor}");
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.destroy();
    }
    let scale = m.scale_factor();
    let pos = m.position().to_logical::<f64>(scale);
    let size = m.size().to_logical::<f64>(scale);
    let builder =
        tauri::WebviewWindowBuilder::new(&app, label, tauri::WebviewUrl::External(parsed))
            .title("AI Disco screen");
    // Fullscreen on the app's own monitor would cover the app with no way to
    // close the screen: use a normal window there (the DJ can maximise it).
    let builder = if shows_app(&app, m) {
        builder
            .position(pos.x + size.width * 0.2, pos.y + size.height * 0.2)
            .inner_size(size.width * 0.6, size.height * 0.6)
    } else {
        builder
            .position(pos.x, pos.y)
            .inner_size(size.width, size.height)
            .decorations(false)
            .fullscreen(true)
    };
    builder.build().map_err(|e| e.to_string())?;
    Ok(())
}

/// True when the main window is on monitor `m`.
fn shows_app(app: &AppHandle, m: &tauri::Monitor) -> bool {
    app.get_webview_window("main")
        .and_then(|w| w.current_monitor().ok().flatten())
        .is_some_and(|a| a.position() == m.position() && a.size() == m.size())
}

const PREVIEW_LABEL: &str = "video-preview";

/// Opens (or brings back) a normal, closable window that shows all screens
/// scaled: `url` is the preview page served by the engine.
#[tauri::command(async)]
fn video_preview(app: AppHandle, url: String) -> Result<(), String> {
    let parsed: tauri::Url = url.parse().map_err(|e| format!("Bad preview URL: {e}"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Preview URLs start with http://".into());
    }
    if let Some(w) = app.get_webview_window(PREVIEW_LABEL) {
        let _ = w.unminimize();
        return w.set_focus().map_err(|e| e.to_string());
    }
    tauri::WebviewWindowBuilder::new(&app, PREVIEW_LABEL, tauri::WebviewUrl::External(parsed))
        .title("AI Disco preview")
        .inner_size(1100.0, 520.0)
        .min_inner_size(320.0, 200.0)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command(async)]
fn video_preview_close(app: AppHandle) {
    if let Some(w) = app.get_webview_window(PREVIEW_LABEL) {
        let _ = w.destroy();
    }
}

/// Switches the main window between real full screen (no title or task
/// bar) and a normal window; returns the new state (#188).
#[tauri::command(async)]
fn window_toggle_fullscreen(window: tauri::WebviewWindow) -> Result<bool, String> {
    let on = !window.is_fullscreen().map_err(|e| e.to_string())?;
    window.set_fullscreen(on).map_err(|e| e.to_string())?;
    Ok(on)
}

#[tauri::command(async)]
fn video_preview_open(app: AppHandle) -> bool {
    app.get_webview_window(PREVIEW_LABEL).is_some()
}

#[tauri::command(async)]
fn youtube_settings(engine: Eng) -> ai_disco_engine::youtube::YouTubeSettings {
    engine.youtube_settings()
}

#[tauri::command(async)]
fn youtube_set_settings(engine: Eng, settings: ai_disco_engine::youtube::YouTubeSettings) {
    engine.set_youtube_settings(settings);
}

#[tauri::command(async)]
fn youtube_status(engine: Eng) -> ai_disco_engine::youtube::YouTubeStatus {
    engine.youtube_status()
}

/// Opens the window to sign in to YouTube (#223).
#[tauri::command(async)]
fn youtube_sign_in(app: tauri::AppHandle, engine: Eng) -> Result<(), String> {
    youtube::sign_in(&app, engine.inner().clone())
}

#[tauri::command(async)]
fn youtube_sign_out(app: tauri::AppHandle, engine: Eng) -> Result<(), String> {
    youtube::sign_out(&app, engine.inner().clone())
}

#[tauri::command(async)]
fn youtube_dismiss_ad_hint(engine: Eng) {
    engine.youtube_dismiss_ad_hint();
}

/// Analysis state of the library's YouTube songs (#222).
#[tauri::command(async)]
fn youtube_songs(engine: Eng) -> Vec<ai_disco_engine::youtube::YouTubeSong> {
    engine.youtube_songs()
}

/// Adds a YouTube link to the playlist (title lookup runs off the UI thread).
#[tauri::command]
async fn youtube_add(engine: Eng<'_>, link: String, next: bool) -> Result<Track, String> {
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || engine.youtube_add(&link, next))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command(async)]
fn mood_settings(engine: Eng) -> MoodSettings {
    engine.mood_settings()
}

#[tauri::command(async)]
fn mood_set_settings(engine: Eng, settings: MoodSettings) {
    engine.set_mood_settings(settings)
}

/// Movement numbers measured from the webcam in the UI (no images).
#[tauri::command(async)]
fn mood_report(engine: Eng, sample: MoodSample) -> Option<Mood> {
    engine.report_mood(sample)
}

#[tauri::command(async)]
fn floor_view(engine: Eng) -> FloorView {
    engine.floor_view()
}

#[tauri::command(async)]
fn floor_reset(engine: Eng) {
    engine.reset_floor();
}

#[tauri::command]
async fn mood_steer(engine: Eng<'_>) -> Result<String, String> {
    let engine = engine.inner().clone();
    engine.steer_to_mood().await.map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn qr_svg(text: String) -> String {
    remote::qr_svg(&text)
}

/// Closes all screen windows on this computer.
#[tauri::command(async)]
fn video_close_all(app: AppHandle) {
    for (label, w) in app.webview_windows() {
        if label.starts_with("screen-") {
            let _ = w.destroy();
        }
    }
}

/// Monitors that show a screen window now.
#[tauri::command(async)]
fn video_open_monitors(app: AppHandle) -> Vec<usize> {
    app.webview_windows()
        .keys()
        .filter_map(|l| l.strip_prefix("screen-")?.parse().ok())
        .collect()
}

#[tauri::command(async)]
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

#[tauri::command(async)]
fn player_state(engine: Eng) -> PlayerState {
    engine.player.state()
}

/// Tempo to show per playlist song, by track id (analyses missing ones).
#[tauri::command(async)]
fn playlist_tempos(engine: Eng) -> std::collections::HashMap<String, f64> {
    engine.playlist_tempos()
}

#[tauri::command(async)]
fn playlist_keys(engine: Eng) -> std::collections::HashMap<String, ai_disco_engine::key::KeyInfo> {
    engine.playlist_keys()
}

/// Writes the app's log to `ai-disco.log` in the settings folder (the one
/// of the previous run is kept as `ai-disco.old.log`), so a problem on the
/// DJ's computer can be looked at afterwards (#274). `RUST_LOG` overrides
/// the level (default: info).
fn start_log(dir: &std::path::Path) {
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("ai-disco.log");
    let _ = std::fs::rename(&path, dir.join("ai-disco.old.log"));
    let Ok(file) = std::fs::File::create(&path) else {
        return;
    };
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer(std::sync::Mutex::new(file))
        .try_init();
    tracing::info!("AI Disco {} started", env!("CARGO_PKG_VERSION"));
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(youtube::plugin())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updater::Pending::default())
        .setup(|app| {
            let config_dir = app.path().app_config_dir().ok();
            if let Some(d) = &config_dir {
                start_log(d);
            }
            let settings = config_dir.map(|d| d.join("settings.json"));
            let engine = Engine::start(settings);
            let port = engine.settings().remote_port;
            let server = remote::start(engine.clone(), port, asset_resolver(app.handle()))
                .map_err(|e| format!("Phone remote could not start on port {port}: {e}"));
            app.manage(Remote(Mutex::new(server)));
            app.manage(engine.clone());
            engine.start_midi();
            youtube::spawn(app.handle().clone(), engine.clone());
            {
                // Adapts the playlist to the crowd when the DJ allows it.
                let engine = engine.clone();
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    loop {
                        tokio::time::sleep(Duration::from_secs(15)).await;
                        if let Some(reason) = engine.auto_steer_tick().await {
                            let _ = handle.emit("mood-steered", reason);
                        }
                    }
                });
            }
            {
                // Replans the next songs every few songs when the DJ allows it.
                let engine = engine.clone();
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    loop {
                        tokio::time::sleep(Duration::from_secs(5)).await;
                        if let Some(p) = engine.auto_replan_tick().await {
                            let _ = handle.emit("replan-proposed", p);
                        }
                    }
                });
            }
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut library = engine.library_version();
                loop {
                    let _ = handle.emit("player-state", engine.player.state());
                    let v = engine.library_version();
                    if v != library {
                        library = v;
                        let _ = handle.emit("library-changed", v);
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the main window ends the party: stop the music and
            // quit, which also closes screen and preview windows (#187).
            if window.label() == "main"
                && matches!(event, tauri::WindowEvent::CloseRequested { .. })
            {
                // Keep the playlist and the position before anything else
                // closes (#274): the exit event below is not always reached.
                if let Some(engine) = window.app_handle().try_state::<Arc<Engine>>() {
                    engine.save_session_now("window closed");
                }
                window.app_handle().exit(0);
            }
        })
        .invoke_handler(tauri::generate_handler![
            engine_info,
            audio_error,
            library_scan,
            library_get,
            library_songs,
            stems_request,
            library_status,
            library_set_settings,
            updates_settings,
            updates_set_settings,
            updates_check,
            updates_open,
            updater::updates_can_install,
            updater::updates_download,
            updater::updates_install,
            wish_find_links,
            wish_open_link,
            youtube_key_status,
            youtube_key_set,
            demo_start,
            playlist_set,
            player_switch,
            song_set_cues,
            player_set_hold,
            player_continue,
            player_next,
            player_pause,
            player_crossfade,
            player_state,
            playlist_tempos,
            playlist_keys,
            wave_decks,
            waveform,
            wave_settings,
            wave_set_settings,
            cue_devices,
            cue_settings,
            cue_set_settings,
            cue_parts,
            cue_play,
            deck_settings,
            deck_set_settings,
            deck_tempo,
            deck_trim,
            deck_strip,
            deck_filter_type,
            deck_cue_point,
            deck_hot_cue,
            deck_stem,
            stem_settings,
            stem_set_settings,
            stem_status,
            stem_benchmark,
            stem_benchmark_start,
            stem_benchmark_stop,
            mixer_status,
            mixer_main_volume,
            mixer_phones_volume,
            mixer_master_cue,
            deck_sync,
            deck_play,
            deck_cue,
            deck_crossfade,
            deck_load_next,
            cue_stop,
            cue_seek,
            cue_status,
            remote_info,
            remote_set_password,
            lights_config,
            lights_set_config,
            lights_templates,
            lights_add_template,
            hue_discover,
            hue_pair,
            hue_paired,
            hue_areas,
            hue_inventory,
            hue_apply,
            lights_focus,
            lights_live,
            control_settings,
            control_set_settings,
            control_run,
            midi_status,
            midi_learn,
            midi_rescan,
            lights_profiles,
            lights_serial_ports,
            lights_audio_inputs,
            lights_import_ofl,
            scene_info,
            scene_preview,
            scene_plan,
            scene_revise,
            scene_adapt,
            scene_approve,
            scenes_to_adapt,
            prepare_event,
            prepare_report,
            lights_identify,
            lights_test_channel,
            lights_rdm_status,
            lights_rdm_scan,
            lights_rdm_identify,
            lights_rdm_apply,
            songs_dir,
            lights_status,
            ai_key_set,
            ai_set_key,
            ai_status,
            ai_set_settings,
            ai_ollama_models,
            ai_plan_playlist,
            votes_feedback,
            votes_settings,
            votes_set_settings,
            history_settings,
            history_set_settings,
            history_events,
            history_event,
            history_export,
            playlists_list,
            playlists_save,
            playlists_load,
            playlists_delete,
            playlists_export_m3u,
            playlists_import_m3u,
            templates_list,
            templates_save,
            templates_apply,
            templates_delete,
            timeline_get,
            timeline_set,
            timeline_plan,
            timeline_use,
            timeline_start_phase,
            timeline_tick,
            replan_view,
            replan_set_settings,
            replan_lock,
            replan_now,
            replan_apply,
            replan_dismiss,
            rules_get,
            rules_set,
            wishes_list,
            wishes_approve,
            wishes_reject,
            wishes_dedication,
            karaoke_vocals_off,
            karaoke_set_vocals_off,
            video_loops,
            guests_settings,
            guests_set_settings,
            images_list,
            images_add,
            images_update,
            images_remove,
            images_file,
            images_settings,
            images_set_settings,
            audio_settings,
            audio_set_settings,
            audio_status,
            audio_record,
            mc_settings,
            mc_set_settings,
            mc_status,
            mc_start,
            mc_end,
            mc_write,
            mic_settings,
            mic_set_settings,
            mic_talk,
            mic_status,
            video_settings,
            video_set_settings,
            video_new_key,
            video_local_port,
            video_monitors,
            video_open,
            video_close_all,
            video_preview,
            video_preview_close,
            video_preview_open,
            video_open_monitors,
            window_toggle_fullscreen,
            qr_svg,
            mood_settings,
            mood_set_settings,
            mood_report,
            mood_steer,
            floor_view,
            floor_reset,
            youtube_settings,
            youtube_set_settings,
            youtube_status,
            youtube_songs,
            youtube_sign_in,
            youtube_sign_out,
            youtube_dismiss_ad_hint,
            youtube_add,
        ])
        .build(tauri::generate_context!())
        .expect("error while building AI Disco")
        .run(|app, event| {
            // Silence the music and leave the rig dark when the app closes
            // (lasers, strobes, fog).
            if let tauri::RunEvent::Exit = event {
                if let Some(engine) = app.try_state::<Arc<Engine>>() {
                    engine.shutdown();
                    engine.lights.shutdown();
                }
            }
        });
}
