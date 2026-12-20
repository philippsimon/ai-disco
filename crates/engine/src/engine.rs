//! The running engine: library, player, audio output and the control loop.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

use crate::images::{EventImage, ImageError, ImageSettings, ImageStore, ImageUpdate};
use crate::library::{self, Track};
use crate::lights::LightConfig;
use crate::lightshow::LightShow;
use crate::mixer::Mixer;
use crate::mood::{Mood, MoodLevel, MoodSample, MoodTracker};
use crate::output::{self, AudioOutput};
use crate::player::Player;
use crate::remote::auth::{Sessions, StoredPassword, MIN_PASSWORD_LEN};
use crate::requests::{self, NewWish, Verdict, Wish, WishError, WishStatus, Wishes};
use crate::settings::MoodSettings;
use crate::settings::{GuestSettings, Settings};
use crate::video::{ShowFrame, VideoSettings};

/// Sample rate used when no audio device is available (CI, headless).
pub const FALLBACK_RATE: u32 = 48_000;

pub struct Engine {
    pub player: Player,
    pub lights: Arc<LightShow>,
    pub(crate) library: Mutex<Vec<Track>>,
    output: Mutex<Option<AudioOutput>>,
    output_error: Option<String>,
    /// Headphone cue player (#83).
    pub(crate) cue: Arc<crate::cue::CuePlayer>,
    /// Sync locks and the deck on the headphones (`decks.rs`, #240).
    pub(crate) dj: Mutex<crate::decks::DjState>,
    /// False for headless engines; the watchdog then leaves output alone.
    audio_enabled: bool,
    settings: Mutex<Settings>,
    settings_path: Option<PathBuf>,
    sessions: Mutex<Sessions>,
    wishes: Mutex<Wishes>,
    /// Song files with light scenes (see `scenes.rs`).
    pub(crate) songs: Mutex<crate::songdb::SongDb>,
    images: Mutex<ImageStore>,
    /// AI light plans being made: (track id, rig hash).
    pub(crate) planning: Mutex<std::collections::HashSet<(String, u64)>>,
    /// Sample rate of the mixer (for decoding songs to preview).
    pub(crate) rate: u32,
    /// Music video per track id (looked up once).
    videos: Mutex<std::collections::HashMap<String, Option<PathBuf>>>,
    /// VJ loops of the visuals folder (scanned once per folder).
    loops: Mutex<Option<(PathBuf, Arc<Vec<crate::vj::LoopClip>>)>>,
    /// What screens saw in the loops.
    loop_tags: Mutex<std::collections::HashMap<String, crate::vj::LoopTags>>,
    /// Start of the show clock that screens sync to.
    started: std::time::Instant,
    mood: Mutex<MoodTracker>,
    /// When and for which mood the playlist was last adapted.
    last_steer: Mutex<Option<(std::time::Instant, MoodLevel)>>,
    /// Watched folders, looked-up metadata, duplicates (`catalog.rs`).
    pub(crate) catalog: Mutex<crate::catalog::Catalog>,
    /// Guest votes and reactions, see `votes.rs`.
    pub(crate) votes: Mutex<crate::votes::Votes>,
    /// Played history of this event, see `history.rs`.
    pub(crate) history: Mutex<crate::history::History>,
    /// Live replanning state (locks, proposal), see `replan.rs`.
    pub(crate) replan: Mutex<crate::replan::ReplanState>,
    /// Pre-event check running in the background (`prepare.rs`).
    pub(crate) prepare: Mutex<crate::prepare::PrepareState>,
    /// Dance-floor reading and what it learned per song (`floor.rs`).
    pub(crate) floor: Mutex<crate::floor::Floor>,
    /// Background waveform and beat analysis (`analyzer.rs`, #180).
    pub(crate) waves: Arc<crate::analyzer::Analyzer>,
    /// Hot cues 2-4 chosen by the AI (#243).
    pub(crate) ai_cues: Arc<crate::aicues::AiCues>,
    /// Stem separation and the decks' stems (#244).
    pub(crate) stems: Arc<crate::stems::Stems>,
    /// YouTube links as a source (`youtube.rs`, #183).
    pub(crate) youtube: crate::youtube::YouTube,
    audio_status: Mutex<AudioStatus>,
    /// MIDI controllers for live control (`control.rs`).
    pub(crate) midi: Arc<crate::control::Midi>,
    /// Text the MC speaks now.
    speaking: Mutex<Option<String>>,
    /// Microphone: talk button, input stream, voice detection.
    mic: Mutex<MicState>,
}

#[derive(Default)]
struct MicState {
    talking: bool,
    input: Option<crate::mic::MicInput>,
    gate: crate::mic::VoiceGate,
    level_db: Option<f32>,
    error: Option<String>,
    /// Control-loop ticks until the next attempt to open the input.
    retry_in: u32,
}

/// Live sound state for the settings view.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioStatus {
    /// Master level in dB after volume and rules.
    pub master_db: f64,
    /// Name of the volume rule that turns the music down now.
    pub rule: Option<String>,
    /// Recent limiter gain reduction in dB (warning above 3 dB).
    pub limiter_db: f32,
    /// How often the audio output was restarted (device lost or stalled).
    pub output_restarts: u32,
    /// True while no output device works.
    pub output_down: bool,
    /// Songs added from the library because the playlist ran out.
    pub emergency_songs: u32,
    /// File the set is being recorded to.
    pub recording: Option<String>,
}

/// Restart the output when its callback has been silent this long.
const OUTPUT_STALL_MS: u64 = 1500;
/// Add songs when the last one has less than this left.
const KEEP_PLAYING_SECS: f64 = 60.0;
/// Songs added at once when the playlist runs out.
const EMERGENCY_SONGS: usize = 5;

/// Mood must hold this long before the playlist adapts by itself.
const STEER_STEADY_SECS: f64 = 90.0;
/// Minimum time between two automatic adaptations.
const STEER_GAP: Duration = Duration::from_secs(300);

/// A song as guests see it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSong {
    pub title: String,
    pub artist: Option<String>,
    pub starts_in_secs: f64,
    /// Comes from a guest wish.
    pub wished: bool,
}

/// What the guest page shows.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestQueue {
    pub open: bool,
    pub now: Option<QueueSong>,
    pub remaining_secs: f64,
    pub upcoming: Vec<QueueSong>,
}

/// Songs shown to guests.
const GUEST_UPCOMING: usize = 15;

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Engine {
    /// Starts the engine with the default audio device (if any) and the
    /// control loop that drives automatic mixing.
    /// Settings are loaded from and saved to `settings_path` if given.
    pub fn start(settings_path: Option<PathBuf>) -> Arc<Self> {
        Self::create(settings_path, true)
    }

    /// Engine without audio output (tests, headless use).
    pub fn headless(settings_path: Option<PathBuf>) -> Arc<Self> {
        Self::create(settings_path, false)
    }

    fn create(settings_path: Option<PathBuf>, audio: bool) -> Arc<Self> {
        let settings = settings_path
            .as_deref()
            .map(Settings::load)
            .unwrap_or_default();
        let (rate, rate_error) = if !audio {
            (FALLBACK_RATE, Some("audio output disabled".to_string()))
        } else {
            match output::default_rate() {
                Ok(r) => (r, None),
                Err(e) => (FALLBACK_RATE, Some(e.to_string())),
            }
        };
        let mixer = Arc::new(Mutex::new(Mixer::new(rate)));
        let (out, output_error) = match rate_error {
            Some(e) => (None, Some(e)),
            None => match output::start(mixer.clone()) {
                Ok(o) => (Some(o), None),
                Err(e) => (None, Some(e.to_string())),
            },
        };
        if let Some(e) = &output_error {
            tracing::warn!("audio output unavailable: {e}");
        }
        let player = Player::new(mixer.clone());
        player.set_crossfade(settings.crossfade_secs);
        let cache_dir = settings_path
            .as_deref()
            .and_then(|p| p.parent())
            .map(|d| d.join("analysis"));
        let songs = crate::songdb::SongDb::open(
            settings_path
                .as_deref()
                .and_then(|p| p.parent())
                .map(|d| d.join("songs")),
        );
        let floor = crate::floor::Floor::open(
            settings_path
                .as_deref()
                .and_then(|p| p.parent())
                .map(|d| d.join("floor.json")),
        );
        let lights = LightShow::new(settings.lights.clone(), cache_dir);
        let images = ImageStore::open(
            settings_path
                .as_deref()
                .and_then(|p| p.parent())
                .map(|d| d.join("images")),
        );
        lights.set_images(images.list().to_vec(), settings.images.clone());
        {
            let l = lights.clone();
            player.set_on_loaded(Arc::new(move |t, pcm| l.track_loaded(t, pcm)));
        }
        lights.spawn_loop(mixer);
        let settings_dir = settings_path
            .as_deref()
            .and_then(|p| p.parent())
            .map(Path::to_path_buf);
        let library = settings
            .music_dir
            .as_deref()
            .filter(|d| d.is_dir())
            .map(library::scan)
            .unwrap_or_default();
        let history_dir = settings_path
            .as_deref()
            .and_then(|p| p.parent())
            .map(|d| d.join("history"));
        let engine = Arc::new(Self {
            player,
            lights,
            library: Mutex::new(library),
            output: Mutex::new(out),
            output_error,
            cue: Arc::new(crate::cue::CuePlayer::new(rate, audio)),
            dj: Default::default(),
            audio_enabled: audio,
            settings: Mutex::new(settings),
            settings_path,
            sessions: Mutex::new(Sessions::default()),
            wishes: Mutex::new(Wishes::default()),
            songs: Mutex::new(songs),
            images: Mutex::new(images),
            planning: Mutex::new(Default::default()),
            rate,
            videos: Mutex::new(std::collections::HashMap::new()),
            loops: Mutex::new(None),
            loop_tags: Mutex::new(std::collections::HashMap::new()),
            started: std::time::Instant::now(),
            mood: Mutex::new(MoodTracker::default()),
            last_steer: Mutex::new(None),
            catalog: Mutex::new(crate::catalog::Catalog::open(
                settings_dir.as_ref().map(|d| d.join("metadata.json")),
            )),
            votes: Mutex::new(Default::default()),
            history: Mutex::new(crate::history::History::new(history_dir)),
            replan: Mutex::new(Default::default()),
            audio_status: Mutex::new(AudioStatus::default()),
            speaking: Mutex::new(None),
            mic: Mutex::new(MicState::default()),
            prepare: Mutex::new(Default::default()),
            midi: crate::control::Midi::new(),
            floor: Mutex::new(floor),
            youtube: Default::default(),
            stems: Arc::new(crate::stems::Stems::new(settings_dir.as_deref())),
            ai_cues: Arc::new(crate::aicues::AiCues::new(
                settings_dir.as_ref().map(|d| d.join("hotcues")),
            )),
            waves: Arc::new(crate::analyzer::Analyzer::new(
                settings_dir
                    .as_ref()
                    .map(|d| crate::waveform::WaveCache::new(d.join("waveforms"))),
            )),
        });
        {
            // The MASTER button plays a copy of the master on the
            // headphones (#242); the DJ's main volume and EQ bands.
            let tap = Arc::new(crate::mixer::MasterTap::new(rate));
            engine.cue.set_master_tap(tap.clone());
            let decks = engine.settings().decks;
            let mut mix = lock(engine.player.mixer());
            mix.tap_out = Some(tap);
            mix.main_target = crate::loudness::db_to_gain(decks.main_db as f64);
            mix.set_three_band(decks.three_band);
        }
        {
            let weak = Arc::downgrade(&engine);
            engine.lights.set_planner(Arc::new(move |t, a| {
                if let Some(e) = weak.upgrade() {
                    e.on_analysed(t, a);
                }
            }));
        }
        if engine.settings().video.key.is_empty() {
            engine.update_settings(|s| s.video.key = crate::video::new_key());
        }
        {
            let weak = Arc::downgrade(&engine);
            engine.lights.set_palette_ai(Arc::new(move |t, l| {
                weak.upgrade()?.palette_from_lyrics(t, l)
            }));
        }
        {
            let weak = Arc::downgrade(&engine);
            engine.player.set_hint_source(Arc::new(move |id| {
                weak.upgrade()
                    .map(|e| e.track_hints(id))
                    .unwrap_or_default()
            }));
            let audio = engine.audio_settings();
            engine.apply_audio(&audio);
        }
        spawn_control_loop(Arc::downgrade(&engine));
        // Tests drive the library themselves (`refresh_library`).
        if !cfg!(test) {
            crate::catalog::spawn_watcher(Arc::downgrade(&engine));
        }
        // Tests run analysis jobs themselves (`analyzer.rs`).
        if !cfg!(test) {
            crate::analyzer::spawn_worker(Arc::downgrade(&engine));
            crate::stems::spawn_worker(Arc::downgrade(&engine));
        }
        engine.youtube_init();
        crate::history::start_recording(&engine);
        crate::playlists::start_session(&engine);
        engine
    }

    /// The app's data folder (next to the settings file), if any.
    pub(crate) fn data_dir(&self) -> Option<&Path> {
        self.settings_path.as_deref().and_then(Path::parent)
    }

    /// Why there is no sound, if there is none.
    pub fn output_error(&self) -> Option<&str> {
        self.output_error.as_deref()
    }

    /// Scans a folder, replaces the library with its songs and remembers
    /// the folder for the next start.
    pub fn scan_library(&self, dir: &Path) -> Vec<Track> {
        self.update_settings(|s| s.music_dir = Some(dir.to_path_buf()));
        self.refresh_library(true);
        self.library()
    }

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    /// Changes settings and saves them.
    pub fn update_settings(&self, f: impl FnOnce(&mut Settings)) {
        let mut s = lock(&self.settings);
        f(&mut s);
        if let Some(p) = &self.settings_path {
            if let Err(e) = s.save(p) {
                tracing::warn!("cannot save settings: {e}");
            }
        }
    }

    /// The model the DJ picked in the AI panel, ready to use.
    pub fn llm(&self) -> Result<crate::llm::Llm, crate::ai::AiError> {
        use crate::llm::{Llm, Provider};
        let ai = self.settings().ai;
        let key = |p| crate::secrets::api_key(p).ok_or(crate::ai::AiError::NoKey);
        Ok(match ai.provider {
            Provider::Claude => Llm::Claude {
                key: key(Provider::Claude)?,
            },
            Provider::Gemini => Llm::Gemini {
                key: key(Provider::Gemini)?,
                model: ai.gemini_model,
            },
            Provider::Ollama => Llm::Ollama {
                url: ai.ollama_url,
                model: ai.ollama_model,
            },
        })
    }

    /// How many songs the model may see: cloud models read the whole
    /// library, local ones get a shortlist (ADR-0005).
    fn shortlist_size(&self, llm: &crate::llm::Llm) -> Option<usize> {
        matches!(llm, crate::llm::Llm::Ollama { .. })
            .then(|| self.settings().ai.local_max_songs.max(50))
    }

    /// Asks the selected AI for a song's colours from its lyrics (blocking;
    /// runs on the light show's palette thread). `None` without a provider
    /// or on errors.
    pub fn palette_from_lyrics(
        &self,
        track: &crate::library::Track,
        lyrics: &crate::lyrics::Lyrics,
    ) -> Option<crate::palette::Palette> {
        let llm = self.llm().ok()?;
        let text = lyrics
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()?;
        rt.block_on(crate::ai::palette_from_lyrics(
            &llm,
            &track.title,
            track.artist.as_deref(),
            &text,
        ))
        .map_err(|e| tracing::info!("no palette from lyrics for {}: {e}", track.title))
        .ok()
    }

    /// Plans a playlist with the selected AI provider, for an occasion or,
    /// without one, simply the best the library allows.
    pub async fn plan_playlist(
        &self,
        req: &crate::ai::PlaylistRequest,
    ) -> Result<crate::ai::GeneratedPlaylist, crate::ai::AiError> {
        let llm = self.llm()?;
        // Remember the occasion: guest wishes are judged against it.
        self.update_settings(|s| s.guests.occasion = req.occasion.trim().to_string());
        let library = self.allowed_library();
        let analyses = self.lights.analyses();
        let shortlist = self.shortlist_size(&llm);
        let req = crate::ai::PlaylistRequest {
            rules: self.settings().rules.prompt_line(),
            history: self.history_prompt(),
            ..req.clone()
        };
        crate::ai::plan_playlist(&llm, &library, &analyses, &req, shortlist).await
    }

    /// Changes the AI settings and saves them.
    pub fn set_ai_settings(&self, ai: crate::settings::AiSettings) {
        self.update_settings(|s| s.ai = ai);
    }

    /// Auto-patch: moves found RDM devices to free addresses (over RDM) and
    /// adds them to the patch with the matched fixture types; saves.
    pub fn rdm_apply(self: &Arc<Self>) {
        use crate::lights::rdm;
        let st = self.lights.rdm_status();
        let moves: Vec<_> = st
            .proposals
            .iter()
            .filter(|p| p.existing.is_none() && p.address > 0 && p.address != p.device.address)
            .map(|p| (p.device.universe, p.device.uid, p.address))
            .collect();
        if !moves.is_empty() {
            self.lights.rdm_queue(rdm::Job::SetAddresses(moves));
        }
        let mut c = self.lights.config();
        rdm::apply(&st.proposals, &mut c.patch, &mut c.profiles);
        self.set_light_config(c);
    }

    /// Changes the light configuration and saves it. The playing and the
    /// next song get new AI light plans if the rig changed.
    pub fn set_light_config(self: &Arc<Self>, c: LightConfig) {
        self.lights.set_config(c.clone());
        self.update_settings(|s| s.lights = c);
        let state = self.player.state();
        let ids: Vec<String> = state
            .current
            .into_iter()
            .chain(state.upcoming.first().map(|u| u.index))
            .filter_map(|i| state.playlist.get(i).map(|t| t.id.clone()))
            .collect();
        for t in self.tracks_by_id(&ids) {
            if let Some(a) = self.lights.analysis(&t.id) {
                self.request_light_plan(&t, a);
            }
        }
    }

    /// Sound settings (loudness normalisation, limiter).
    pub fn audio_settings(&self) -> crate::settings::AudioSettings {
        self.settings().audio
    }

    /// Changes the sound settings, applies them at once and saves them.
    pub fn set_audio_settings(&self, a: crate::settings::AudioSettings) {
        let a = a.clamped();
        self.apply_audio(&a);
        self.update_settings(|s| s.audio = a);
    }

    fn apply_audio(&self, a: &crate::settings::AudioSettings) {
        let mut mix = lock(self.player.mixer());
        mix.limiter = a
            .limiter
            .then(|| crate::loudness::Limiter::new(mix.rate, a.ceiling_db));
        drop(mix);
        self.player
            .set_beat_mix(a.beat_match.then_some(a.max_tempo_change_pct / 100.0));
        self.player.set_transition_style(a.transition_style);
        self.apply_volume_at(crate::volume::local_minute());
    }

    /// Sets the master level from the volume and the rules active at
    /// `minute` after local midnight.
    fn apply_volume_at(&self, minute: u32) {
        let a = lock(&self.settings).audio.clone();
        let rule_db = crate::volume::level_at(&a.rules, minute);
        let target = crate::loudness::db_to_gain(a.volume_db + rule_db);
        let mut mix = lock(self.player.mixer());
        mix.master_target = target;
        let reduction = mix.take_limiter_reduction_db();
        drop(mix);
        let mut st = lock(&self.audio_status);
        st.master_db = ((a.volume_db + rule_db) * 10.0).round() / 10.0;
        st.rule = a
            .rules
            .iter()
            .find(|r| r.active_at(minute) && r.level_db < 0.0)
            .map(|r| r.name.clone());
        // Remember the strongest reduction of the last seconds.
        st.limiter_db = (st.limiter_db * 0.8).max(reduction);
    }

    /// Master level, active rule and how hard the limiter works.
    pub fn audio_status(&self) -> AudioStatus {
        lock(&self.audio_status).clone()
    }

    /// Called once a second by the control loop.
    fn audio_tick(&self) {
        self.apply_volume_at(crate::volume::local_minute());
        self.watch_output();
        if lock(&self.settings).audio.keep_playing {
            self.keep_playing();
        }
    }

    /// Restarts the audio output when the device vanished or the stream
    /// stalled; the mixer and playlist keep their state, so the music goes
    /// on where it was (on the new default device if the old one is gone).
    fn watch_output(&self) {
        if !self.audio_enabled {
            return;
        }
        let mut out = lock(&self.output);
        if out
            .as_ref()
            .is_some_and(|o| !o.health.is_dead(OUTPUT_STALL_MS))
        {
            return;
        }
        let had_output = out.take().is_some();
        let result = output::start(self.player.mixer().clone());
        let mut st = lock(&self.audio_status);
        match result {
            Ok(o) => {
                *out = Some(o);
                st.output_restarts += 1;
                st.output_down = false;
                tracing::warn!("audio output restarted");
            }
            Err(e) => {
                if had_output || !st.output_down {
                    tracing::warn!("no audio output: {e}");
                }
                st.output_down = true;
            }
        }
    }

    /// Never run dry: when the last song is about to end, add songs from
    /// the library (not played in this playlist yet, else the oldest).
    fn keep_playing(&self) {
        let s = self.player.state();
        let Some(cur) = s.current else { return };
        if s.paused
            || cur + 1 < s.playlist.len()
            || s.duration_secs - s.position_secs > KEEP_PLAYING_SECS
        {
            return;
        }
        let picks = emergency_picks(&self.library(), &s.playlist, EMERGENCY_SONGS);
        if picks.is_empty() {
            return;
        }
        let n = picks.len() as u32;
        self.player.insert(s.playlist.len(), picks);
        lock(&self.audio_status).emergency_songs += n;
        tracing::info!("playlist ran out: added {n} songs from the library");
    }

    pub fn mc_settings(&self) -> crate::announce::McSettings {
        self.settings().mc
    }

    pub fn set_mc_settings(&self, mut mc: crate::announce::McSettings) {
        mc.duck_db = mc.duck_db.clamp(-40.0, 0.0);
        for (i, a) in mc.announcements.iter_mut().enumerate() {
            if a.id.is_empty() {
                a.id = format!("a{}-{i}", crate::output::now_ms());
            }
        }
        self.update_settings(|s| s.mc = mc);
    }

    /// An announcement starts: duck the music, calm the lights, show the
    /// text on the screens.
    pub fn announce_start(&self, text: &str) {
        *lock(&self.speaking) = Some(text.trim().to_string());
        self.update_duck();
    }

    /// Ducks the music and calms the lights while the MC speaks, a talk
    /// button is held or the microphone hears a voice.
    fn update_duck(&self) {
        let s = self.settings();
        let mic_on = {
            let m = lock(&self.mic);
            m.talking || m.gate.is_open()
        };
        let mc_on = lock(&self.speaking).is_some();
        let db = [(mic_on, s.mic.duck_db), (mc_on, s.mc.duck_db)]
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, db)| *db)
            .fold(None, |acc: Option<f64>, d| {
                Some(acc.map_or(d, |a| a.min(d)))
            });
        lock(self.player.mixer()).duck_target = db.map_or(1.0, crate::loudness::db_to_gain);
        self.lights
            .set_calm(db.map(|_| crate::announce::CALM_LIGHTS));
    }

    pub fn mic_settings(&self) -> crate::mic::MicSettings {
        self.settings().mic
    }

    pub fn set_mic_settings(&self, mut m: crate::mic::MicSettings) {
        m.threshold_db = m.threshold_db.clamp(-70.0, 0.0);
        m.hold_secs = m.hold_secs.clamp(0.2, 10.0);
        m.duck_db = m.duck_db.clamp(-40.0, 0.0);
        self.update_settings(|s| s.mic = m);
        let mut st = lock(&self.mic);
        st.retry_in = 0;
        st.error = None;
    }

    /// A talk button (desktop or phone) is pressed or released.
    pub fn set_talking(&self, on: bool) {
        lock(&self.mic).talking = on;
        self.update_duck();
    }

    pub fn mic_status(&self) -> crate::mic::MicStatus {
        let m = lock(&self.mic);
        crate::mic::MicStatus {
            talking: m.talking,
            voice: m.gate.is_open(),
            level_db: m.level_db,
            error: m.error.clone(),
        }
    }

    /// Called ten times a second: listens to the microphone in voice mode.
    fn mic_tick(&self) {
        let s = self.settings().mic;
        let voice_mode = s.mode == crate::mic::MicMode::Voice;
        let level = {
            let mut m = lock(&self.mic);
            if !voice_mode || !self.audio_enabled {
                // Not listening: reset the gate once when the microphone stops,
                // and leave it alone otherwise (levels may come from elsewhere,
                // e.g. tests feeding the gate directly).
                let was_listening = m.input.take().is_some();
                m.level_db = None;
                if !was_listening {
                    return;
                }
                None
            } else {
                if m.input.is_none() {
                    if m.retry_in > 0 {
                        m.retry_in -= 1;
                    } else {
                        match crate::mic::start() {
                            Ok(i) => {
                                m.input = Some(i);
                                m.error = None;
                            }
                            Err(e) => {
                                m.error = Some(e);
                                m.retry_in = 50;
                            }
                        }
                    }
                }
                m.input.as_ref().map(|i| i.take_level_db())
            }
        };
        self.feed_voice(level, &s);
    }

    /// Feeds a microphone level (None = not listening) to the voice gate.
    fn feed_voice(&self, level: Option<f32>, s: &crate::mic::MicSettings) {
        let changed = {
            let mut m = lock(&self.mic);
            m.level_db = level.map(|l| (l * 10.0).round() / 10.0);
            let was = m.gate.is_open();
            let now = match level {
                Some(l) => m.gate.update(l, 0.1, s),
                None => {
                    m.gate = Default::default();
                    false
                }
            };
            was != now
        };
        if changed {
            self.update_duck();
        }
    }

    /// The announcement is over; a scheduled one (`id`) is marked done.
    pub fn announce_end(&self, id: Option<&str>) {
        *lock(&self.speaking) = None;
        self.update_duck();
        if let Some(id) = id {
            self.update_settings(|s| {
                if let Some(a) = s.mc.announcements.iter_mut().find(|a| a.id == id) {
                    a.done = true;
                }
            });
        }
    }

    /// What is spoken now and which scheduled announcement is due.
    pub fn mc_status(&self) -> crate::announce::McStatus {
        self.mc_status_at(crate::volume::local_minute())
    }

    fn mc_status_at(&self, minute: u32) -> crate::announce::McStatus {
        let speaking = lock(&self.speaking).clone();
        let due = if speaking.is_some() {
            None
        } else {
            self.settings().mc.due(minute).cloned()
        };
        crate::announce::McStatus { speaking, due }
    }

    /// Lets the AI write an announcement for `what` in `language`.
    pub async fn write_announcement(&self, what: &str, language: &str) -> Result<String, String> {
        let llm = self.llm().map_err(|e| e.to_string())?;
        let occasion = self.settings().guests.occasion;
        crate::announce::write(&llm, &occasion, what, language)
            .await
            .map_err(|e| e.to_string())
    }

    /// Starts or stops recording the master output; returns the file.
    pub fn set_recording(&self, on: bool) -> Result<Option<PathBuf>, String> {
        let mut mix = lock(self.player.mixer());
        if !on {
            mix.recorder = None;
            lock(&self.audio_status).recording = None;
            return Ok(None);
        }
        if let Some(r) = &mix.recorder {
            return Ok(Some(r.path.clone()));
        }
        let dir = self
            .settings_path
            .as_deref()
            .and_then(|p| p.parent())
            .map(|d| d.join("recordings"))
            .unwrap_or_else(|| std::env::temp_dir().join("ai-disco-recordings"));
        let name = chrono::Local::now()
            .format("set-%Y-%m-%d-%H%M%S.wav")
            .to_string();
        let r = crate::recorder::Recorder::start(&dir.join(name), mix.rate)
            .map_err(|e| e.to_string())?;
        let path = r.path.clone();
        mix.recorder = Some(r);
        lock(&self.audio_status).recording = Some(path.display().to_string());
        Ok(Some(path))
    }

    /// Measured loudness of a track in LUFS, once it was analysed.
    pub fn track_loudness(&self, track_id: &str) -> Option<f64> {
        self.lights.analysis(track_id).and_then(|a| a.loudness)
    }

    /// Normalisation gain for a track: 1.0 when switched off or not yet
    /// measured.
    pub fn track_gain(&self, track_id: &str) -> f32 {
        let a = lock(&self.settings).audio.clone();
        match (a.normalize, self.track_loudness(track_id)) {
            (true, Some(lufs)) => crate::loudness::normalisation_gain(lufs, a.target_lufs),
            _ => 1.0,
        }
    }

    /// Gain and cue points for a track: the DJ's cue points from the song
    /// file win over the detected ones.
    pub fn track_hints(&self, track_id: &str) -> crate::player::TrackHints {
        let a = self.lights.analysis(track_id);
        let (dj_in, dj_out) = lock(&self.songs)
            .get(track_id)
            .map(|r| (r.cue_in, r.cue_out))
            .unwrap_or_default();
        let cue_out = dj_out.or(a.as_ref().and_then(|a| a.cue_out));
        // A YouTube song's silent deck may be longer than the video (its
        // length was unknown when it was loaded): end with the video.
        let video_end =
            crate::youtube::video_of_track(track_id).and_then(|v| self.youtube_duration(v));
        let cue_out = match (cue_out, video_end) {
            (Some(o), Some(e)) => Some(o.min(e)),
            (o, e) => o.or(e),
        };
        crate::player::TrackHints {
            gain: self.track_gain(track_id),
            cue_in: dj_in.or(a.as_ref().map(|a| a.cue_in)).unwrap_or(0.0),
            cue_out,
            analysis: a,
        }
    }

    /// Sets the DJ's cue points of a song (None = detected) and saves them
    /// in its song file.
    pub fn set_cue_points(&self, track_id: &str, cue_in: Option<f64>, cue_out: Option<f64>) {
        let mut songs = lock(&self.songs);
        if let Some(mut r) = songs.get(track_id).cloned() {
            r.cue_in = cue_in.map(|v| v.max(0.0));
            r.cue_out = cue_out.map(|v| v.max(0.0));
            songs.save(r);
        }
    }

    /// Sets how a song waits for its moment (None = plays normally).
    pub fn set_hold(&self, track_id: &str, hold: Option<crate::player::Hold>) {
        self.player.set_hold(track_id, hold);
    }

    /// The held moment is over: mix into the next song on the next downbeat.
    pub fn continue_hold(&self) {
        self.player.continue_hold();
    }

    pub fn set_crossfade(&self, secs: f64) {
        self.player.set_crossfade(secs);
        let secs = self.player.state().crossfade_secs;
        self.update_settings(|s| s.crossfade_secs = secs);
    }

    /// Sets the DJ remote password and logs out all remote sessions.
    pub fn set_remote_password(&self, password: &str) -> Result<(), String> {
        if password.chars().count() < MIN_PASSWORD_LEN {
            return Err(format!(
                "The password needs at least {MIN_PASSWORD_LEN} characters."
            ));
        }
        let stored = StoredPassword::new(password);
        self.update_settings(|s| s.remote_password = Some(stored));
        lock(&self.sessions).clear();
        Ok(())
    }

    pub fn remote_password_set(&self) -> bool {
        lock(&self.settings).remote_password.is_some()
    }

    /// Returns a session token if the password is right.
    pub fn remote_login(&self, password: &str) -> Option<String> {
        let ok = lock(&self.settings)
            .remote_password
            .as_ref()
            .is_some_and(|p| p.verify(password));
        ok.then(|| lock(&self.sessions).create())
    }

    pub fn remote_token_valid(&self, token: &str) -> bool {
        lock(&self.sessions).valid(token)
    }

    pub fn library(&self) -> Vec<Track> {
        self.library
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Replaces the library without scanning (tests).
    #[cfg(test)]
    pub(crate) fn set_library_for_tests(&self, tracks: Vec<Track>) {
        *lock(&self.library) = tracks;
    }

    /// Finds library tracks by id, keeping the given order.
    /// Songs by id: from the library, else from the playlist (YouTube songs
    /// and others that are not in the library, #220).
    pub fn tracks_by_id(&self, ids: &[String]) -> Vec<Track> {
        let playlist = self.player.state().playlist;
        let lib = lock(&self.library);
        ids.iter()
            .filter_map(|id| {
                lib.iter()
                    .chain(playlist.iter())
                    .find(|t| &t.id == id)
                    .cloned()
                    .or_else(|| self.youtube_known(id))
            })
            .collect()
    }

    pub fn guest_settings(&self) -> GuestSettings {
        lock(&self.settings).guests.clone()
    }

    pub fn set_guest_settings(&self, g: GuestSettings) {
        self.update_settings(|s| s.guests = g);
    }

    /// What the guest page shows: playing song and the next songs.
    pub fn guest_queue(&self) -> GuestQueue {
        let state = self.player.state();
        let wished: std::collections::HashSet<String> = lock(&self.wishes)
            .all()
            .iter()
            .filter(|w| w.status == WishStatus::Scheduled)
            .flat_map(|w| w.tracks.iter().map(|t| t.id.clone()))
            .collect();
        let song = |t: &crate::Track, starts: f64| QueueSong {
            title: t.title.clone(),
            artist: t.artist.clone(),
            starts_in_secs: starts,
            wished: wished.contains(&t.id),
        };
        GuestQueue {
            open: self.guest_settings().enabled,
            now: state
                .current
                .and_then(|c| state.playlist.get(c))
                .map(|t| song(t, 0.0)),
            remaining_secs: (state.duration_secs - state.position_secs).max(0.0),
            upcoming: state
                .upcoming
                .iter()
                .take(GUEST_UPCOMING)
                .filter_map(|u| {
                    state
                        .playlist
                        .get(u.index)
                        .map(|t| song(t, u.starts_in_secs))
                })
                .collect(),
        }
    }

    /// Stores a guest wish; judge it next with [`Engine::judge_wish`].
    pub fn add_wish(&self, mut w: NewWish) -> Result<Wish, WishError> {
        if !self.guest_settings().enabled {
            return Err(WishError::Closed);
        }
        // A picked song names the wish exactly; drop picks that do not check out.
        w.pick = w
            .pick
            .take()
            .filter(|_| w.kind == requests::WishKind::Song)
            .and_then(|p| p.sanitize(&self.library()));
        lock(&self.wishes).add(w, std::time::Instant::now())
    }

    /// Stores a kiosk guest's cart of song wishes; judge each next.
    pub fn add_wish_cart(&self, items: Vec<NewWish>) -> Result<Vec<Wish>, WishError> {
        if !self.guest_settings().enabled {
            return Err(WishError::Closed);
        }
        let library = self.library();
        let items = items
            .into_iter()
            .map(|mut w| {
                w.kind = requests::WishKind::Song;
                w.pick = w.pick.take().and_then(|p| p.sanitize(&library));
                w
            })
            .collect();
        lock(&self.wishes).add_cart(items, std::time::Instant::now())
    }

    /// Finds and judges a wish (the selected AI provider if it is set up,
    /// otherwise a local text match) and schedules it or leaves it to the DJ.
    pub async fn judge_wish(&self, id: u64) {
        let Some(wish) = lock(&self.wishes).get_mut(id).map(|w| w.clone()) else {
            return;
        };
        let library = self.library();
        let state = self.player.state();
        let mut verdict = None;
        if let Ok(llm) = self.llm() {
            let cur = state.current.unwrap_or(0);
            let recent: Vec<_> = state
                .current
                .and_then(|c| state.playlist.get(c.saturating_sub(5)..=c))
                .map(<[_]>::to_vec)
                .unwrap_or_default();
            let upcoming: Vec<_> = state
                .playlist
                .iter()
                .skip(cur + 1)
                .take(5)
                .cloned()
                .collect();
            let occasion = self.with_rules(&self.guest_settings().occasion);
            let ctx = crate::ai::WishContext {
                occasion: &occasion,
                recent: &recent,
                upcoming: &upcoming,
                mood: self.mood().map(|m| m.level),
            };
            let analyses = self.lights.analyses();
            let shortlist = self.shortlist_size(&llm);
            match crate::ai::judge_wish(
                &llm, &library, &analyses, &ctx, wish.kind, &wish.text, shortlist,
            )
            .await
            {
                Ok(v) => verdict = Some(v),
                Err(e) => tracing::warn!("wish judge failed, using local match: {e}"),
            }
        }
        let mut verdict = verdict
            .unwrap_or_else(|| requests::local_verdict(wish.kind, &wish.text, &library, &state));
        // The guest picked a library song: that is the song, whatever matched.
        let picked = wish
            .pick
            .as_ref()
            .and_then(|p| p.track_id.as_deref())
            .and_then(|id| library.iter().find(|t| t.id == id));
        if let Some(t) = picked {
            verdict.tracks = vec![t.clone()];
        }
        // The guest picked a YouTube video and no library song matched: play
        // the video through the YouTube source (#183).
        if verdict.tracks.is_empty() && wish.kind == requests::WishKind::Song {
            if let Some(p) = wish
                .pick
                .as_ref()
                .filter(|p| p.source == crate::songsearch::PickSource::Youtube)
            {
                if let Some(id) = p.video_id.as_deref() {
                    verdict.tracks = vec![crate::youtube::track(
                        id,
                        Some(p.title.clone()),
                        p.artist.clone(),
                        p.duration_secs.unwrap_or(0.0),
                    )];
                    if verdict.reason.is_empty() || verdict.reason == "Not in the music library." {
                        verdict.reason = "YouTube video picked by the guest.".into();
                    }
                }
            }
        }
        match self.screen_verdict(verdict) {
            Ok(v) => self.apply_verdict(id, v),
            Err((tracks, reason)) => {
                if let Some(w) = lock(&self.wishes).get_mut(id) {
                    w.status = WishStatus::Blocked;
                    w.reason = reason;
                    w.tracks = tracks;
                }
            }
        }
    }

    /// Schedules a judged wish or parks it for the DJ.
    pub fn apply_verdict(&self, id: u64, v: Verdict) {
        let auto = self.guest_settings().auto_accept;
        let mut wishes = lock(&self.wishes);
        let Some(w) = wishes.get_mut(id) else { return };
        w.reason = v.reason;
        w.tracks = v.tracks;
        w.status = if w.tracks.is_empty() {
            WishStatus::NotFound
        } else {
            WishStatus::NeedsApproval
        };
        if v.fits && auto && !w.tracks.is_empty() {
            self.schedule(&mut wishes, id);
        }
    }

    fn schedule(&self, wishes: &mut Wishes, id: u64) {
        let pos = wishes.insert_position(&self.player.state());
        let Some(w) = wishes.get_mut(id) else { return };
        self.player.insert(pos, w.tracks.clone());
        w.status = WishStatus::Scheduled;
    }

    /// Where songs that jump the queue go: after the next song and after
    /// scheduled guest wishes.
    pub(crate) fn wish_insert_position(&self) -> usize {
        lock(&self.wishes).insert_position(&self.player.state())
    }

    /// The DJ plays a waiting wish anyway.
    pub fn approve_wish(&self, id: u64) -> Result<(), String> {
        let mut wishes = lock(&self.wishes);
        let w = wishes.get_mut(id).ok_or("Unknown wish.")?;
        if w.tracks.is_empty() {
            return Err("No song found for this wish.".into());
        }
        if !matches!(
            w.status,
            WishStatus::NeedsApproval | WishStatus::Rejected | WishStatus::Blocked
        ) {
            return Err("This wish is not waiting for approval.".into());
        }
        w.reason = "Approved by the DJ.".into();
        self.schedule(&mut wishes, id);
        Ok(())
    }

    /// The DJ shows a guest's dedication on the screens, or hides it.
    pub fn decide_dedication(&self, id: u64, show: bool) -> Result<(), String> {
        lock(&self.wishes).decide_dedication(id, show)
    }

    pub fn reject_wish(&self, id: u64) -> Result<(), String> {
        let mut wishes = lock(&self.wishes);
        let w = wishes.get_mut(id).ok_or("Unknown wish.")?;
        w.status = WishStatus::Rejected;
        w.reason = "The DJ decided against it.".into();
        Ok(())
    }

    /// All wishes for the DJ, newest first.
    pub fn wishes(&self) -> Vec<Wish> {
        let state = self.player.state();
        let mut w = lock(&self.wishes);
        w.refresh(&state);
        w.all()
    }

    /// A guest device's wishes with their estimated start.
    pub fn guest_wishes(&self, guest: &str) -> Vec<requests::GuestWish> {
        let state = self.player.state();
        let mut w = lock(&self.wishes);
        w.refresh(&state);
        w.for_guest(guest, &state)
    }

    /// Event images (logos, photos) for the show.
    pub fn images(&self) -> Vec<EventImage> {
        lock(&self.images).list().to_vec()
    }

    /// Adds an image file to the event images.
    pub fn add_image(&self, path: &Path) -> Result<EventImage, ImageError> {
        let bytes = std::fs::read(path).map_err(|e| ImageError::Io(e.to_string()))?;
        if bytes.len() > crate::images::MAX_BYTES {
            return Err(ImageError::TooLarge);
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.change_images(|s| s.add(&name, &bytes))
    }

    pub fn update_image(&self, id: &str, u: ImageUpdate) -> Result<EventImage, ImageError> {
        self.change_images(|s| s.update(id, u))
    }

    pub fn remove_image(&self, id: &str) -> Result<(), ImageError> {
        self.change_images(|s| s.remove(id))
    }

    /// The stored image file and its MIME type.
    pub fn image_file(&self, id: &str) -> Option<(PathBuf, String)> {
        lock(&self.images).file(id)
    }

    pub fn image_settings(&self) -> ImageSettings {
        lock(&self.settings).images.clone()
    }

    pub fn set_image_settings(&self, settings: ImageSettings) {
        self.update_settings(|s| s.images = settings);
        self.lights.set_images(self.images(), self.image_settings());
    }

    fn change_images<T>(
        &self,
        f: impl FnOnce(&mut ImageStore) -> Result<T, ImageError>,
    ) -> Result<T, ImageError> {
        let out = f(&mut lock(&self.images));
        self.lights.set_images(self.images(), self.image_settings());
        out
    }

    pub fn video_settings(&self) -> VideoSettings {
        lock(&self.settings).video.clone()
    }

    /// Saves screens and the video folder; the screen key stays.
    pub fn set_video_settings(&self, mut v: VideoSettings) {
        v.key = self.video_settings().key;
        v.overlays = v.overlays.cleaned();
        for sc in &mut v.screens {
            sc.crop = sc.crop.clamped();
        }
        lock(&self.videos).clear();
        *lock(&self.loops) = None;
        self.update_settings(|s| s.video = v);
    }

    /// Projection mapping of one screen, set by dragging its corners on the
    /// screen itself; `None` resets it.
    pub fn set_screen_corners(&self, id: &str, corners: Option<crate::video::Corners>) {
        let corners = corners.and_then(crate::video::clamp_corners);
        self.update_settings(|s| {
            if let Some(sc) = s.video.screens.iter_mut().find(|sc| sc.id == id) {
                sc.corners = corners;
            }
        });
    }

    /// New screen key: screens with the old URL stop showing.
    pub fn new_video_key(&self) -> String {
        let key = crate::video::new_key();
        self.update_settings(|s| s.video.key = key.clone());
        key
    }

    pub fn video_key_valid(&self, key: &str) -> bool {
        let real = self.video_settings().key;
        !real.is_empty() && crate::remote::auth::constant_time_eq(real.as_bytes(), key.as_bytes())
    }

    /// VJ loops in the visuals folder (empty without one).
    pub fn vj_loops(&self) -> Arc<Vec<crate::vj::LoopClip>> {
        let Some(dir) = self.video_settings().loops_dir else {
            return Arc::default();
        };
        let mut cache = lock(&self.loops);
        if let Some((d, l)) = cache.as_ref() {
            if *d == dir {
                return l.clone();
            }
        }
        let l = Arc::new(crate::vj::scan(&dir));
        *cache = Some((dir, l.clone()));
        l
    }

    /// File of a VJ loop.
    pub fn loop_path(&self, id: &str) -> Option<PathBuf> {
        self.vj_loops()
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.path.clone())
    }

    /// A screen reports what it saw in a loop.
    pub fn offer_loop_tags(&self, id: &str, tags: crate::vj::LoopTags) {
        if self.vj_loops().iter().any(|c| c.id == id) {
            if let Some(t) = tags.sanitized() {
                lock(&self.loop_tags).insert(id.to_string(), t);
            }
        }
    }

    /// Clip mix for the lead deck, if the AI VJ is on and it has no video.
    fn vj_frame(&self, lead: &crate::video::ShowDeck) -> Option<crate::vj::VjFrame> {
        if lead.has_video {
            return None;
        }
        let loops = self.vj_loops();
        if loops.is_empty() {
            return None;
        }
        let section_start = self
            .lights
            .analysis(&lead.track_id)
            .and_then(|a| a.section_at(lead.position).map(|s| s.start))
            .unwrap_or(0.0);
        let seed = format!("{}/{section_start:.2}", lead.track_id);
        let tags = lock(&self.loop_tags);
        Some(crate::vj::VjFrame {
            clips: crate::vj::choose(&loops, &tags, &seed, &lead.palette, lead.energy),
            beats_per_cut: crate::vj::beats_per_cut(lead.section, lead.energy),
        })
    }

    /// Music video file of a library track, if there is one.
    pub fn video_path(&self, track_id: &str) -> Option<PathBuf> {
        if let Some(p) = lock(&self.videos).get(track_id) {
            return p.clone();
        }
        // A YouTube song has no file: screens embed the video (#183).
        if crate::youtube::video_of_track(track_id).is_some() {
            return None;
        }
        let track = self.tracks_by_id(&[track_id.to_string()]).pop()?;
        let dir = self.video_settings().video_dir;
        let p = crate::video::find_video(&track, dir.as_deref());
        lock(&self.videos).insert(track_id.to_string(), p.clone());
        p
    }

    /// Karaoke: lead vocals removed from the output (#100).
    pub fn vocals_off(&self) -> bool {
        lock(self.player.mixer()).vocals.enabled
    }

    pub fn set_vocals_off(&self, off: bool) {
        lock(self.player.mixer()).vocals.enabled = off;
    }

    /// Milliseconds on the show clock.
    pub fn clock_ms(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }

    /// What screens show now.
    pub fn show_frame(&self) -> ShowFrame {
        let (audible, paused) = {
            let m = self
                .player
                .mixer()
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            (m.audible(), m.paused)
        };
        let at_ms = self.clock_ms();
        let ids: Vec<String> = audible.iter().map(|(id, _, _)| id.clone()).collect();
        let tracks = self.tracks_by_id(&ids);
        let lights = self.lights.status();
        let cfg = self.lights.config();
        let decks = audible
            .iter()
            .map(|(id, pos, gain)| {
                let analysis = self.lights.analysis(id);
                let mut d = crate::video::show_deck(
                    tracks.iter().find(|t| &t.id == id),
                    id,
                    *pos,
                    *gain,
                    analysis.as_deref(),
                    self.video_path(id).is_some(),
                );
                if let Some(v) = crate::youtube::video_of_track(id) {
                    d.youtube_id = Some(v.to_string());
                    d.has_video = true;
                }
                d.has_lyrics = self.lights.lyrics(id).is_some_and(|l| !l.lines.is_empty());
                let p = self.lights.palette(id);
                d.palette = p.colors.clone();
                d.palette_source = p.source;
                d
            })
            .collect::<Vec<_>>();
        let video = self.video_settings();
        let vj = if video.clip_mix {
            decks.first().and_then(|d| self.vj_frame(d))
        } else {
            None
        };
        let mut overlays = video.overlays;
        overlays.wish_qr &= self.guest_settings().enabled;
        let dedication = audible
            .first()
            .filter(|(_, pos, _)| *pos < requests::DEDICATION_SECS)
            .and_then(|(id, _, _)| lock(&self.wishes).dedication_for(id));
        ShowFrame {
            at_ms,
            playing: !paused,
            decks,
            color: lights.color,
            effects: video.effects,
            strobe_allowed: cfg.show.strobe_allowed,
            image: lights.image,
            watermark: crate::images::watermark(lock(&self.images).list()).map(|i| i.id.clone()),
            overlays,
            dedication,
            vj,
            camera: video.camera.enabled.then_some(video.camera),
            announcement: self
                .settings()
                .mc
                .show_text
                .then(|| lock(&self.speaking).clone())
                .flatten(),
        }
    }

    pub fn mood_settings(&self) -> MoodSettings {
        lock(&self.settings).mood.clone()
    }

    pub fn set_mood_settings(&self, m: MoodSettings) {
        if !m.enabled || !m.lights {
            self.lights.set_crowd(None);
        }
        if !m.enabled {
            *lock(&self.mood) = MoodTracker::default();
        }
        self.update_settings(|s| s.mood = m);
    }

    /// A camera measurement from the desktop UI (numbers only, no images).
    pub fn report_mood(&self, sample: MoodSample) -> Option<Mood> {
        let cfg = self.mood_settings();
        if !cfg.enabled {
            return None;
        }
        let now = std::time::Instant::now();
        let mood = {
            let mut t = lock(&self.mood);
            t.add(sample, now);
            t.mood(now)
        };
        self.observe_floor(sample);
        if cfg.lights {
            self.lights.set_crowd(mood.map(|m| m.energy));
        }
        mood
    }

    /// Current crowd mood; `None` when the camera is off.
    pub fn mood(&self) -> Option<Mood> {
        if !self.mood_settings().enabled {
            return None;
        }
        lock(&self.mood).mood(std::time::Instant::now())
    }

    /// Lets the chosen AI pick the next songs for the crowd's mood and puts them
    /// after the next song (and after scheduled guest wishes).
    pub async fn steer_to_mood(&self) -> Result<String, crate::ai::AiError> {
        let llm = self.llm()?;
        let mood = self.mood();
        let state = self.player.state();
        let library = self.allowed_library();
        let recent: Vec<_> = state
            .current
            .and_then(|c| state.playlist.get(c.saturating_sub(8)..=c))
            .map(<[_]>::to_vec)
            .unwrap_or_default();
        let upcoming: Vec<_> = state
            .playlist
            .iter()
            .skip(state.current.map(|c| c + 1).unwrap_or(0))
            .take(6)
            .cloned()
            .collect();
        let occasion = self.with_floor(&self.with_rules(&self.guest_settings().occasion));
        let ctx = crate::ai::WishContext {
            occasion: &occasion,
            recent: &recent,
            upcoming: &upcoming,
            mood: mood.map(|m| m.level),
        };
        let analyses = self.lights.analyses();
        let shortlist = self.shortlist_size(&llm);
        let (tracks, reason) =
            crate::ai::steer_playlist(&llm, &library, &analyses, &ctx, shortlist).await?;
        let pos = lock(&self.wishes).insert_position(&self.player.state());
        self.player.insert(pos, tracks);
        if let Some(m) = mood {
            *lock(&self.last_steer) = Some((std::time::Instant::now(), m.level));
        }
        Ok(reason)
    }

    /// Called every few seconds: adapts the playlist when the DJ allows it
    /// and the mood has changed and held for a while.
    pub async fn auto_steer_tick(&self) -> Option<String> {
        let cfg = self.mood_settings();
        if !(cfg.enabled && cfg.steer) || self.llm().is_err() {
            return None;
        }
        let mood = self.mood()?;
        if mood.steady_secs < STEER_STEADY_SECS {
            return None;
        }
        let due = match *lock(&self.last_steer) {
            None => true,
            Some((at, level)) => level != mood.level && at.elapsed() >= STEER_GAP,
        };
        if !due || self.player.state().current.is_none() {
            return None;
        }
        match self.steer_to_mood().await {
            Ok(reason) => Some(reason),
            Err(e) => {
                tracing::warn!("mood steering failed: {e}");
                // Do not retry at once.
                *lock(&self.last_steer) = Some((std::time::Instant::now(), mood.level));
                None
            }
        }
    }

    /// Saves the session and stops audio output (the app closes).
    pub fn shutdown(&self) {
        // Keep the playlist and the position for the next start (#238).
        if self.data_dir().is_some() {
            self.save_session(&self.session());
        }
        lock(&self.output).take();
    }
}

/// Up to `n` library songs for an empty queue: ones not in the playlist
/// first (in library order, starting after a position that changes with
/// the playlist so it is not always the same songs), else the songs that
/// played longest ago.
fn emergency_picks(library: &[Track], playlist: &[Track], n: usize) -> Vec<Track> {
    if library.is_empty() {
        return Vec::new();
    }
    let in_list = |t: &Track| playlist.iter().any(|p| p.id == t.id);
    let offset = playlist.len() * 7 % library.len();
    let rotated = library[offset..].iter().chain(&library[..offset]);
    let mut picks: Vec<Track> = rotated.filter(|t| !in_list(t)).take(n).cloned().collect();
    let last = playlist.last().map(|t| t.id.clone());
    for t in playlist {
        if picks.len() >= n {
            break;
        }
        if Some(&t.id) != last.as_ref() && !picks.iter().any(|p| p.id == t.id) {
            picks.push(t.clone());
        }
    }
    picks
}

fn spawn_control_loop(engine: Weak<Engine>) {
    std::thread::Builder::new()
        .name("engine-control".into())
        .spawn(move || {
            let mut n: u64 = 0;
            loop {
                let Some(e) = engine.upgrade() else { break };
                e.player.tick();
                e.decks_tick();
                e.attach_stems();
                e.mic_tick();
                if n.is_multiple_of(10) {
                    e.audio_tick();
                }
                drop(e);
                n += 1;
                std::thread::sleep(Duration::from_millis(100));
            }
        })
        .expect("spawn control loop");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reordering_keeps_youtube_songs_in_the_playlist() {
        let e = Engine::headless(None);
        let a = crate::youtube::track("aaaaaaaaaaa", Some("A".into()), None, 100.0);
        let b = crate::youtube::track("bbbbbbbbbbb", Some("B".into()), None, 100.0);
        e.player.set_playlist(vec![a.clone(), b.clone()]);
        // The UI sends the new order as ids (playlist_set).
        let moved = e.tracks_by_id(&[b.id.clone(), a.id.clone()]);
        assert_eq!(moved, vec![b.clone(), a.clone()]);

        // Saved with the playlist and loaded again into an empty one.
        let dir = tempfile::tempdir().unwrap();
        let e = Engine::headless(Some(dir.path().join("config/settings.json")));
        e.player.set_playlist(vec![a.clone(), b.clone()]);
        let s = e
            .save_playlist("Party", &[a.id.clone(), b.id.clone()])
            .unwrap();
        assert_eq!(s.songs, 2);
        let e = Engine::headless(Some(dir.path().join("config/settings.json")));
        let l = e.load_playlist(&s.id).unwrap();
        assert!(l.missing.is_empty());
        let ids: Vec<String> = l.tracks.iter().map(|t| t.id.clone()).collect();
        assert_eq!(e.tracks_by_id(&ids), vec![a, b]);
    }

    #[test]
    fn mood_is_off_by_default_and_needs_no_images() {
        let e = Engine::headless(None);
        let s = MoodSample {
            movement: 0.2,
            spread: 0.9,
        };
        assert!(e.report_mood(s).is_none(), "camera mood is opt-in");
        assert!(e.mood().is_none());
        e.set_mood_settings(MoodSettings {
            enabled: true,
            ..Default::default()
        });
        let m = e.report_mood(s).unwrap();
        assert_eq!(m.level, MoodLevel::Wild);
        assert_eq!(e.mood().unwrap().level, MoodLevel::Wild);
        e.set_mood_settings(MoodSettings::default());
        assert!(e.mood().is_none());
    }

    #[test]
    fn audio_settings_are_clamped_and_drive_the_limiter() {
        let e = Engine::headless(None);
        assert!(
            lock(e.player.mixer()).limiter.is_some(),
            "limiter on by default"
        );
        e.set_audio_settings(crate::settings::AudioSettings {
            limiter: false,
            target_lufs: 3.0,
            ..Default::default()
        });
        assert!(lock(e.player.mixer()).limiter.is_none());
        assert_eq!(e.audio_settings().target_lufs, -6.0);
        // Unknown tracks are not changed.
        assert_eq!(e.track_gain("nope"), 1.0);
    }

    fn t(id: &str) -> Track {
        Track {
            id: id.into(),
            path: format!("{id}.mp3").into(),
            title: id.into(),
            artist: None,
            album: None,
            genre: None,
            year: None,
            duration_secs: 100.0,
        }
    }

    #[test]
    fn emergency_picks_prefer_unplayed_songs() {
        let lib: Vec<Track> = ["a", "b", "c", "d"].iter().map(|i| t(i)).collect();
        let list = vec![t("a"), t("b")];
        let ids = |v: Vec<Track>| v.into_iter().map(|t| t.id).collect::<Vec<_>>();
        let picks = ids(emergency_picks(&lib, &list, 2));
        assert_eq!(picks.len(), 2);
        assert!(picks.iter().all(|p| p == "c" || p == "d"));
        // All played: oldest first, never the one playing now.
        assert_eq!(ids(emergency_picks(&lib[..2], &list, 5)), ["a"]);
        assert!(emergency_picks(&[], &list, 5).is_empty());
    }

    #[test]
    fn announcements_duck_and_are_spoken_once() {
        use crate::announce::{Announcement, McSettings};
        let e = Engine::headless(None);
        e.set_mc_settings(McSettings {
            announcements: vec![Announcement {
                title: "Dinner".into(),
                text: "Dinner is served!".into(),
                at: Some("19:30".into()),
                ..Default::default()
            }],
            ..Default::default()
        });
        let due = e.mc_status_at(19 * 60 + 31).due.unwrap();
        assert!(!due.id.is_empty());
        e.announce_start(&due.text);
        assert!(lock(e.player.mixer()).duck_target < 0.2);
        assert_eq!(
            e.show_frame().announcement.as_deref(),
            Some("Dinner is served!")
        );
        assert_eq!(e.mc_status_at(19 * 60 + 31).due, None, "not while speaking");
        e.announce_end(Some(&due.id));
        assert_eq!(lock(e.player.mixer()).duck_target, 1.0);
        assert_eq!(e.show_frame().announcement, None);
        assert_eq!(e.mc_status_at(19 * 60 + 31).due, None, "spoken once");
    }

    #[test]
    fn talking_and_voice_duck_the_music() {
        let e = Engine::headless(None);
        let duck = |e: &Engine| lock(e.player.mixer()).duck_target;
        e.set_talking(true);
        assert!((duck(&e) - crate::loudness::db_to_gain(-15.0)).abs() < 1e-6);
        assert!(e.mic_status().talking);
        // The MC is quieter still: the lower level wins.
        e.announce_start("Hello");
        assert!((duck(&e) - crate::loudness::db_to_gain(-18.0)).abs() < 1e-6);
        e.announce_end(None);
        e.set_talking(false);
        assert_eq!(duck(&e), 1.0);
        let s = crate::mic::MicSettings::default();
        e.feed_voice(Some(-10.0), &s);
        assert!(e.mic_status().voice);
        assert!(duck(&e) < 1.0);
        e.feed_voice(None, &s);
        assert_eq!(duck(&e), 1.0);
    }

    #[test]
    fn set_recording_writes_a_file() {
        let e = Engine::headless(None);
        let path = e.set_recording(true).unwrap().unwrap();
        assert!(path.exists());
        assert!(e.audio_status().recording.is_some());
        assert_eq!(e.set_recording(false).unwrap(), None);
        assert!(e.audio_status().recording.is_none());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn volume_rules_turn_the_master_down() {
        let e = Engine::headless(None);
        e.set_audio_settings(crate::settings::AudioSettings {
            volume_db: -3.0,
            rules: vec![crate::volume::VolumeRule {
                name: "Quiet hours".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        e.apply_volume_at(23 * 60);
        let s = e.audio_status();
        assert_eq!(s.master_db, -9.0);
        assert_eq!(s.rule.as_deref(), Some("Quiet hours"));
        let target = lock(e.player.mixer()).master_target;
        assert!((target - crate::loudness::db_to_gain(-9.0)).abs() < 1e-6);
        e.apply_volume_at(12 * 60);
        assert_eq!(e.audio_status().master_db, -3.0);
        assert_eq!(e.audio_status().rule, None);
    }
}
