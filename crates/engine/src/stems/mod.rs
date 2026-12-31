//! Stems per deck (#244, ADR-0012): a background worker separates the
//! songs of the decks and the playlist into vocals, melody, bass and drums
//! ahead of play, then the rest of the library song by song (#278),
//! caches them per content hash and model, and hands them to the decks,
//! where the DJ mutes and unmutes them.
//!
//! The model (SCNet by default, SCNet-large, HT-Demucs or Stem Fission) and
//! ONNX Runtime are downloaded on first use. With a suitable graphics card
//! the models run on it (#319). Without stems a deck plays as before.

pub mod benchmark;
pub mod dsp;
mod fission;
pub mod gpu;
pub mod models;
pub mod runtime;
pub mod store;
pub mod worker;

use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::decode::resample_stereo;
use crate::engine::lock;
use crate::engine::Engine;
use crate::Track;
use models::ModelId;
use store::StemStore;

/// Sample rate the models work at.
const MODEL_RATE: u32 = 44_100;
/// Songs whose stems stay decoded in memory (the decks and the next ones).
const KEEP_DECODED: usize = 4;
/// Wait after a failed download before trying again.
const RETRY_AFTER: Duration = Duration::from_secs(120);
/// Wait before the library pass looks again when it had nothing to do.
const LIBRARY_RECHECK: Duration = Duration::from_secs(60);

/// A stem the DJ can mute, in the order of the deck's buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stem {
    Vocals,
    Melody,
    Bass,
    Drums,
}

impl Stem {
    pub fn index(self) -> usize {
        match self {
            Stem::Vocals => 0,
            Stem::Melody => 1,
            Stem::Bass => 2,
            Stem::Drums => 3,
        }
    }
}

/// The DJ's stem settings (Settings > Sound).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StemSettings {
    /// Separate the playlist's songs in the background.
    pub enabled: bool,
    pub model: ModelId,
    /// Size limit of the stems cache in GB.
    pub cache_gb: f64,
    /// Run the models on the graphics card where there is a suitable one.
    pub gpu: bool,
}

impl Default for StemSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            model: ModelId::Scnet,
            cache_gb: 4.0,
            gpu: true,
        }
    }
}

impl StemSettings {
    pub fn clamped(mut self) -> Self {
        if !self.cache_gb.is_finite() {
            self.cache_gb = 4.0;
        }
        self.cache_gb = self.cache_gb.clamp(0.5, 200.0);
        self
    }

    fn limit_bytes(&self) -> u64 {
        (self.cache_gb * 1e9) as u64
    }
}

/// Stems of a song for a deck: interleaved stereo at the mixer's rate.
/// Melody is not stored: it is the mix less the three.
#[derive(Debug, Default)]
pub struct StemPcm {
    pub vocals: Vec<f32>,
    pub drums: Vec<f32>,
    pub bass: Vec<f32>,
}

/// What the worker does right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum StemPhase {
    #[default]
    Idle,
    /// Downloading ONNX Runtime.
    Runtime,
    /// Downloading the model.
    Model,
    /// Separating a song.
    Separating,
    /// The last download or separation failed (see `error`).
    Error,
    /// No ONNX Runtime for this computer (Intel Macs).
    Unavailable,
}

/// A model as the settings show it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatus {
    pub id: ModelId,
    pub downloaded: bool,
    pub bytes: u64,
    /// SDR in dB: vocals, drums, bass, melody.
    pub sdr: [f32; 4],
    pub licence_unclear: bool,
    /// Runs only on a graphics card.
    pub needs_gpu: bool,
    /// False when it needs a graphics card this computer does not have.
    pub available: bool,
}

/// State of the stems for the settings.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StemStatus {
    pub phase: StemPhase,
    /// 0..1 of the current download or song.
    pub progress: f64,
    pub title: Option<String>,
    pub error: Option<String>,
    /// Playlist songs with stems (of any model), of `total`.
    pub ready: usize,
    pub total: usize,
    pub cache_bytes: u64,
    pub models: Vec<ModelStatus>,
    /// The graphics card the models can run on.
    pub gpu: Option<gpu::Gpu>,
}

#[derive(Default)]
struct State {
    phase: StemPhase,
    progress: f64,
    title: Option<String>,
    /// Track id of the song being separated.
    separating: Option<String>,
    /// Songs the DJ asked to split with a given model, oldest first (#291).
    requests: VecDeque<(String, ModelId)>,
    error: Option<String>,
    failed_at: Option<Instant>,
    /// Songs that cannot be separated (decoding or the model failed).
    failed: HashSet<(String, ModelId)>,
    /// Decoded stems: (track id, stems), newest last.
    decoded: VecDeque<(String, Arc<StemPcm>)>,
    /// The library pass found nothing to do; look again after this.
    library_idle_until: Option<Instant>,
    /// The graphics card failed: SCNet and HT-Demucs run on the CPU until
    /// the DJ changes the stem settings.
    gpu_failed: bool,
    benchmark: benchmark::State,
}

/// The stems service of the engine.
pub struct Stems {
    /// Models and ONNX Runtime; `None` in tests without a settings folder.
    models_dir: Option<PathBuf>,
    pub(crate) store: Option<StemStore>,
    state: Mutex<State>,
}

impl Stems {
    /// Stems under the settings folder `dir` (`stems/`, `stem-models/`).
    pub fn new(dir: Option<&Path>) -> Self {
        Self {
            models_dir: dir.map(|d| d.join("stem-models")),
            store: dir.map(|d| StemStore::new(d.join("stems"))),
            state: Mutex::new(State::default()),
        }
    }

    /// Decoded stems of a song, of whichever model separated it (#290).
    pub fn decoded(&self, track_id: &str) -> Option<Arc<StemPcm>> {
        lock(&self.state)
            .decoded
            .iter()
            .find(|(id, _)| id == track_id)
            .map(|(_, s)| s.clone())
    }

    fn keep_decoded(&self, track_id: &str, stems: Arc<StemPcm>) {
        let mut st = lock(&self.state);
        st.decoded.retain(|(id, _)| id != track_id);
        st.decoded.push_back((track_id.to_string(), stems));
        while st.decoded.len() > KEEP_DECODED {
            st.decoded.pop_front();
        }
    }

    fn set_phase(&self, phase: StemPhase, progress: f64, title: Option<String>) {
        let mut st = lock(&self.state);
        st.phase = phase;
        st.progress = progress;
        st.title = title;
        st.separating = None;
    }

    fn fail(&self, error: String) {
        tracing::warn!("stems: {error}");
        let mut st = lock(&self.state);
        st.phase = StemPhase::Error;
        st.separating = None;
        st.error = Some(error);
        st.failed_at = Some(Instant::now());
    }

    fn runtime_path(&self) -> Option<PathBuf> {
        let (_, inner) = models::runtime_download()?;
        Some(
            self.models_dir
                .as_ref()?
                .join(format!("onnxruntime-{}", models::RUNTIME_VERSION))
                .join(models::runtime_file_name(inner)),
        )
    }

    fn plugin_path(&self) -> Option<PathBuf> {
        let (_, libs) = models::gpu_plugin_download()?;
        Some(
            self.models_dir
                .as_ref()?
                .join(format!("webgpu-{}", models::GPU_PLUGIN_VERSION))
                .join(libs.first()?),
        )
    }

    /// Downloads `d`, a package, and unpacks `inner` files of it.
    fn fetch_libs(
        &self,
        d: &models::Download,
        inner: &[(String, PathBuf)],
        go_on: &dyn Fn() -> bool,
    ) -> Result<(), String> {
        let dir = self.models_dir.as_ref().ok_or("no data folder")?;
        self.set_phase(StemPhase::Runtime, 0.0, None);
        let archive = dir.join(d.url.rsplit('/').next().unwrap_or("package.tgz"));
        models::fetch(d, &archive, &mut |p| {
            lock(&self.state).progress = p;
            go_on()
        })?;
        let unpacked = inner.iter().try_for_each(|(name, to)| {
            std::fs::create_dir_all(to.parent().unwrap_or(dir)).map_err(|e| e.to_string())?;
            models::unpack(&archive, name, to)
        });
        let _ = std::fs::remove_file(&archive);
        unpacked
    }

    /// Downloads ONNX Runtime, the model and what the GPU needs when
    /// missing; their paths.
    fn ensure_files(
        &self,
        model: ModelId,
        gpu: bool,
        go_on: &dyn Fn() -> bool,
    ) -> Result<Files, String> {
        let dir = self.models_dir.clone().ok_or("no data folder")?;
        let (rt, inner) = models::runtime_download().ok_or("unavailable")?;
        let lib = self.runtime_path().ok_or("unavailable")?;
        if !lib.is_file() {
            self.fetch_libs(&rt, &[(inner.to_string(), lib.clone())], go_on)?;
        }
        let accel = if !gpu {
            worker::Accel::Cpu
        } else if cfg!(target_os = "macos") && !model.info().needs_gpu {
            // CoreML is part of ONNX Runtime on Macs.
            worker::Accel::CoreMl
        } else {
            let (package, libs) = models::gpu_plugin_download().ok_or("unavailable")?;
            let plugin = self.plugin_path().ok_or("unavailable")?;
            if !plugin.is_file() {
                // The plugin itself last: when it is there, all are.
                let files: Vec<(String, PathBuf)> = libs
                    .iter()
                    .rev()
                    .map(|l| {
                        (
                            format!("onnxruntime_ep_webgpu/{l}"),
                            plugin.with_file_name(l),
                        )
                    })
                    .collect();
                self.fetch_libs(&package, &files, go_on)?;
            }
            worker::Accel::WebGpu(plugin)
        };
        let missing = model.missing(&dir);
        if !missing.is_empty() {
            self.set_phase(StemPhase::Model, 0.0, None);
            let total: u64 = missing.iter().map(|f| f.download.bytes).sum();
            let mut done = 0;
            for f in missing {
                models::fetch(&f.download, &dir.join(f.name), &mut |p| {
                    lock(&self.state).progress =
                        (done as f64 + p * f.download.bytes as f64) / total as f64;
                    go_on()
                })?;
                done += f.download.bytes;
            }
        }
        models::write_graph(&dir, model)?;
        Ok(Files {
            lib,
            model: models::model_path(&dir, model),
            accel,
        })
    }

    /// Whether `model` should run on the graphics card now.
    fn use_gpu(&self, model: ModelId, s: &StemSettings) -> bool {
        model.info().needs_gpu || (s.gpu && gpu::best().is_some() && !lock(&self.state).gpu_failed)
    }
}

/// What a separation needs on disk, and where it runs.
struct Files {
    lib: PathBuf,
    model: PathBuf,
    accel: worker::Accel,
}

/// The app itself as a stem worker.
fn worker_command() -> std::io::Result<std::process::Command> {
    let mut c = std::process::Command::new(std::env::current_exe()?);
    c.arg(worker::ARG);
    Ok(c)
}

impl Engine {
    pub fn stem_settings(&self) -> StemSettings {
        self.settings().stems
    }

    pub fn set_stem_settings(&self, s: StemSettings) {
        let mut s = s.clamped();
        if !s.model.available() {
            s.model = ModelId::Scnet;
        }
        self.update_settings(|x| x.stems = s.clone());
        let mut st = lock(&self.stems.state);
        // A new model or a retry: forget the last error.
        st.error = None;
        st.failed_at = None;
        st.gpu_failed = false;
        if st.phase == StemPhase::Error {
            st.phase = StemPhase::Idle;
        }
    }

    pub fn stem_status(&self) -> StemStatus {
        let s = self.stem_settings();
        let stems = &self.stems;
        let models = ModelId::ALL
            .iter()
            .map(|&id| {
                let info = id.info();
                ModelStatus {
                    id,
                    downloaded: stems
                        .models_dir
                        .as_ref()
                        .is_some_and(|d| id.missing(d).is_empty()),
                    bytes: id.bytes(),
                    sdr: info.sdr,
                    licence_unclear: info.licence_unclear,
                    needs_gpu: info.needs_gpu,
                    available: id.available(),
                }
            })
            .collect();
        let playlist = self.player.state().playlist;
        let songs: Vec<&Track> = playlist
            .iter()
            .filter(|t| !crate::youtube::is_youtube(t))
            .collect();
        let ready = match &stems.store {
            Some(store) => songs
                .iter()
                .filter(|t| {
                    crate::waveform::content_hash(&t.path)
                        .is_some_and(|h| store.model_of(&h, s.model).is_some())
                })
                .count(),
            None => 0,
        };
        let st = lock(&stems.state);
        let phase = if models::runtime_download().is_none() {
            StemPhase::Unavailable
        } else {
            st.phase
        };
        StemStatus {
            phase,
            progress: st.progress,
            title: st.title.clone(),
            error: st.error.clone(),
            ready,
            total: songs.len(),
            cache_bytes: stems.store.as_ref().map_or(0, StemStore::size),
            models,
            gpu: gpu::best().cloned(),
        }
    }

    /// Mutes or unmutes a stem of a song's deck (#244).
    pub fn deck_stem(
        &self,
        track_id: &str,
        stem: Stem,
        on: bool,
    ) -> Result<(), crate::decks::DeckError> {
        if crate::youtube::video_of_track(track_id).is_some() {
            return Err(crate::decks::DeckError::YouTubeStems);
        }
        let cached = self.has_cached_stems(track_id);
        let mut mix = lock(self.player.mixer());
        if !on && !mix.has_stems(track_id) && !cached {
            return Err(crate::decks::DeckError::NoStems);
        }
        let mut c = mix.controls(track_id);
        c.stems[stem.index()] = on;
        mix.set_controls(track_id, c);
        Ok(())
    }

    /// The deck's stem buttons: `None` while the song has no stems. A
    /// song whose stems are in the cache counts too, also before its deck
    /// plays (the next song) or while they are decoded.
    pub(crate) fn deck_stems(&self, track_id: &str) -> Option<[bool; 4]> {
        let loaded = lock(self.player.mixer()).has_stems(track_id);
        (loaded || self.has_cached_stems(track_id))
            .then(|| lock(self.player.mixer()).controls(track_id).stems)
    }

    /// True when the stems of the song are in the cache (any model).
    fn has_cached_stems(&self, track_id: &str) -> bool {
        let Some(store) = &self.stems.store else {
            return false;
        };
        self.tracks_by_id(&[track_id.to_string()])
            .first()
            .filter(|t| !crate::youtube::is_youtube(t))
            .and_then(|t| crate::waveform::content_hash(&t.path))
            .is_some_and(|h| store.model_of(&h, self.stem_settings().model).is_some())
    }

    /// Decodes the cached stems of the songs on the decks and the next one
    /// (own thread, so a long separation never keeps a deck without its
    /// stems). False when there was nothing to do.
    pub(crate) fn stem_decode_step(&self) -> bool {
        let s = self.stem_settings();
        let Some(store) = self.stems.store.clone() else {
            return false;
        };
        if !s.enabled {
            return false;
        }
        for track in self.urgent_tracks() {
            if crate::youtube::is_youtube(&track) || self.stems.decoded(&track.id).is_some() {
                continue;
            }
            let Some(hash) = crate::waveform::content_hash(&track.path) else {
                continue;
            };
            let Some(model) = store.model_of(&hash, s.model) else {
                continue;
            };
            match store.get(&hash, model) {
                Some(st) => {
                    let pcm = Arc::new(to_deck_rate(st, store::RATE, self.rate));
                    self.stems.keep_decoded(&track.id, pcm);
                }
                None => {
                    let _ = std::fs::remove_file(store.path(&hash, model));
                }
            }
            return true;
        }
        false
    }

    /// A song on a deck (or next) still needs separating: a job for
    /// another song gives way to it.
    fn urgent_needs_stems(&self, except: &str, model: ModelId) -> bool {
        let Some(store) = &self.stems.store else {
            return false;
        };
        let failed = lock(&self.stems.state).failed.clone();
        self.urgent_tracks().iter().any(|t| {
            t.id != except
                && !crate::youtube::is_youtube(t)
                && !failed.contains(&(t.id.clone(), model))
                && crate::waveform::content_hash(&t.path)
                    .is_some_and(|h| store.model_of(&h, model).is_none())
        })
    }

    /// Hands decoded stems to the decks that wait for them (control loop).
    pub(crate) fn attach_stems(&self) {
        let waiting = lock(self.player.mixer()).decks_without_stems();
        for id in waiting {
            if let Some(st) = self.stems.decoded(&id) {
                lock(self.player.mixer()).attach_stems(&id, &st);
            }
        }
    }

    /// Songs the stems worker cares about, most urgent first, and whether
    /// each is urgent (on a deck or next).
    fn stem_candidates(&self) -> Vec<(Track, bool)> {
        let urgent = self.urgent_tracks();
        let st = self.player.state();
        let start = st.current.unwrap_or(0);
        let mut out: Vec<(Track, bool)> = urgent.into_iter().map(|t| (t, true)).collect();
        for t in st
            .playlist
            .iter()
            .skip(start)
            .chain(st.playlist.iter().take(start))
        {
            if out.iter().all(|(x, _)| x.id != t.id) {
                out.push((t.clone(), false));
            }
        }
        out.retain(|(t, _)| !crate::youtube::is_youtube(t));
        out
    }

    /// One step of the stems worker; false when there was nothing to do.
    fn stem_step(self: &Arc<Self>) -> bool {
        let mut s = self.stem_settings();
        if !s.model.available() {
            // The settings come from a computer with another card.
            s.model = ModelId::Scnet;
        }
        let stems = self.stems.clone();
        let Some(store) = stems.store.clone() else {
            return false;
        };
        // The DJ waits for a benchmark: it goes first, also with stems off.
        if self.benchmark_step() {
            return true;
        }
        if !s.enabled || models::runtime_download().is_none() {
            return false;
        }
        if let Some(at) = lock(&stems.state).failed_at {
            if at.elapsed() < RETRY_AFTER {
                return false;
            }
        }
        // Songs the DJ asked to split again with another model come first.
        let request = lock(&stems.state).requests.pop_front();
        if let Some((id, model)) = request {
            let Some(track) = self.tracks_by_id(std::slice::from_ref(&id)).pop() else {
                return true;
            };
            let Some(hash) = crate::waveform::content_hash(&track.path) else {
                return true;
            };
            let s = StemSettings { model, ..s };
            self.separate_song(&track, &hash, false, false, true, &s);
            return true;
        }
        for (track, urgent) in self.stem_candidates() {
            if lock(&stems.state)
                .failed
                .contains(&(track.id.clone(), s.model))
            {
                continue;
            }
            let Some(hash) = crate::waveform::content_hash(&track.path) else {
                continue;
            };
            // Stems of any model count: a song is separated only once (#290).
            // Cached stems of the decks are decoded by `stem_decode_step`.
            if store.model_of(&hash, s.model).is_some() {
                continue;
            }
            self.separate_song(&track, &hash, urgent, false, false, &s);
            return true;
        }
        self.stem_library_step(&store, &s)
    }

    /// The rest of the library, song by song, once the decks and the
    /// playlist have their stems (#278). Library songs only fill free room
    /// in the cache, so they never push playlist songs out.
    fn stem_library_step(self: &Arc<Self>, store: &StemStore, s: &StemSettings) -> bool {
        match self.next_library_song(store, s) {
            Some((track, hash)) => {
                self.separate_song(&track, &hash, false, true, false, s);
                true
            }
            None => {
                lock(&self.stems.state).library_idle_until = Some(Instant::now() + LIBRARY_RECHECK);
                false
            }
        }
    }

    /// The next library song without stems, while the cache has room.
    fn next_library_song(&self, store: &StemStore, s: &StemSettings) -> Option<(Track, String)> {
        if lock(&self.stems.state)
            .library_idle_until
            .is_some_and(|t| Instant::now() < t)
            || store.size() >= s.limit_bytes() / 10 * 9
        {
            return None;
        }
        let library = lock(&self.library).clone();
        library.into_iter().find_map(|track| {
            if crate::youtube::is_youtube(&track)
                || lock(&self.stems.state)
                    .failed
                    .contains(&(track.id.clone(), s.model))
            {
                return None;
            }
            let hash = crate::waveform::content_hash(&track.path)?;
            store
                .model_of(&hash, s.model)
                .is_none()
                .then_some((track, hash))
        })
    }

    /// Separates one song and stores its stems.
    fn separate_song(
        self: &Arc<Self>,
        track: &Track,
        hash: &str,
        urgent: bool,
        library: bool,
        asked: bool,
        s: &StemSettings,
    ) {
        let stems = self.stems.clone();
        let weak = Arc::downgrade(self);
        let model = s.model;
        // A library song gives way as soon as the playlist gets a new song.
        let playlist: HashSet<String> = if library {
            self.player
                .state()
                .playlist
                .into_iter()
                .map(|t| t.id)
                .collect()
        } else {
            HashSet::new()
        };
        // Stop when the DJ turns stems off or picks another model (unless
        // the DJ asked for this model for this song). A song that is not on
        // a deck gives way when a deck's song still needs its stems.
        let id = track.id.clone();
        let go_on = move || {
            weak.upgrade().is_some_and(|e| {
                let now = e.settings().stems;
                now.enabled
                    && !e.benchmark_waits()
                    && (asked || now.model == model || !now.model.available())
                    && (urgent || !e.urgent_needs_stems(&id, now.model))
                    && (!library
                        || e.player
                            .state()
                            .playlist
                            .iter()
                            .all(|t| playlist.contains(&t.id)))
            })
        };
        let on_gpu = stems.use_gpu(model, s);
        let files = match stems.ensure_files(model, on_gpu, &go_on) {
            Ok(p) => p,
            Err(e) if e == "cancelled" => {
                stems.set_phase(StemPhase::Idle, 0.0, None);
                return;
            }
            Err(e) => return stems.fail(format!("download: {e}")),
        };
        stems.set_phase(StemPhase::Separating, 0.0, Some(track.title.clone()));
        lock(&stems.state).separating = Some(track.id.clone());
        let (stereo, rate) = match crate::decode::decode_native(&track.path, |_, _| go_on()) {
            Ok(d) => d,
            Err(crate::Error::Cancelled) => return stems.set_phase(StemPhase::Idle, 0.0, None),
            Err(e) => {
                tracing::warn!("stems: cannot decode {}: {e}", track.title);
                lock(&stems.state).failed.insert((track.id.clone(), model));
                return stems.set_phase(StemPhase::Idle, 0.0, None);
            }
        };
        let stereo = resample_stereo(&stereo, rate, MODEL_RATE);
        let (l, r): (Vec<f32>, Vec<f32>) = stereo
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| (f[0], f[1]))
            .unzip();
        drop(stereo);
        let Some(dir) = stems.models_dir.as_ref().map(|d| d.join("jobs")) else {
            return;
        };
        let command = match worker_command() {
            Ok(c) => c,
            Err(e) => return stems.fail(format!("worker: {e}")),
        };
        let result = worker::separate(command, &files, model, &dir, &l, &r, &mut |p| {
            lock(&stems.state).progress = p;
            go_on()
        });
        drop((l, r));
        let sources = match result {
            Ok(s) => s,
            Err(worker::WorkerError::Cancelled) => {
                return stems.set_phase(StemPhase::Idle, 0.0, None)
            }
            // The graphics card cannot run it: the CPU does, from now on.
            Err(worker::WorkerError::Load(e) | worker::WorkerError::Failed(e))
                if on_gpu && !model.info().needs_gpu =>
            {
                tracing::warn!("stems: the graphics card failed, using the CPU: {e}");
                lock(&stems.state).gpu_failed = true;
                return stems.set_phase(StemPhase::Idle, 0.0, None);
            }
            Err(worker::WorkerError::Load(e)) if on_gpu => {
                return stems.fail(format!("graphics card: {e}"));
            }
            Err(worker::WorkerError::Load(e)) => {
                // A broken download is fetched again next time.
                let _ = std::fs::remove_file(&files.model);
                return stems.fail(format!("model: {e}"));
            }
            Err(worker::WorkerError::Failed(e)) => {
                lock(&stems.state).failed.insert((track.id.clone(), model));
                return stems.fail(format!("separation of {}: {e}", track.title));
            }
        };
        let interleave = |i: usize| -> Vec<f32> {
            let [l, r] = &sources[i];
            l.iter().zip(r).flat_map(|(a, b)| [*a, *b]).collect()
        };
        // Peak lanes of the four stems for the coloured waveforms.
        let waves: [Vec<u8>; 4] = [dsp::VOCALS, dsp::OTHER, dsp::BASS, dsp::DRUMS].map(|i| {
            let mut b = crate::waveform::WaveBuilder::new();
            b.push(&interleave(i), MODEL_RATE);
            b.finish().peak
        });
        let three = [
            interleave(dsp::VOCALS),
            interleave(dsp::DRUMS),
            interleave(dsp::BASS),
        ];
        drop(sources);
        if urgent {
            let pcm = StemPcm {
                vocals: resample_stereo(&three[0], MODEL_RATE, self.rate),
                drums: resample_stereo(&three[1], MODEL_RATE, self.rate),
                bass: resample_stereo(&three[2], MODEL_RATE, self.rate),
            };
            stems.keep_decoded(&track.id, Arc::new(pcm));
        }
        let stored = three.map(|s| resample_stereo(&s, MODEL_RATE, store::RATE));
        if let Some(store) = &stems.store {
            if let Err(e) = store.put(hash, model, &stored, s.limit_bytes()) {
                return stems.fail(format!("cache: {e}"));
            }
            if let Err(e) = store.put_waves(hash, model, &waves) {
                tracing::warn!("stems: cannot store the stem waves: {e}");
            }
            if asked {
                // The new stems replace the song's old ones.
                store.remove_others(hash, model);
                lock(&stems.state).decoded.retain(|(id, _)| *id != track.id);
            }
        }
        stems.set_phase(StemPhase::Idle, 0.0, None);
    }
}

/// Stems of a library song for the library view (#291).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongStems {
    /// The model whose stems are cached (the chosen one first).
    pub model: Option<ModelId>,
    /// 0..1 while the song is being separated.
    pub separating: Option<f64>,
    /// The model the DJ asked to split the song with, while it waits.
    pub queued: Option<ModelId>,
}

impl Engine {
    /// Stems of a song: which model separated it, or how far it is.
    pub fn song_stems(&self, track: &Track) -> SongStems {
        let st = lock(&self.stems.state);
        let separating =
            (st.separating.as_deref() == Some(track.id.as_str())).then_some(st.progress);
        let queued = st
            .requests
            .iter()
            .find(|(id, _)| *id == track.id)
            .map(|(_, m)| *m);
        drop(st);
        let model = match &self.stems.store {
            Some(store) if !crate::youtube::is_youtube(track) => {
                crate::waveform::content_hash(&track.path)
                    .and_then(|h| store.model_of(&h, self.settings().stems.model))
            }
            _ => None,
        };
        SongStems {
            model,
            separating,
            queued,
        }
    }

    /// Splits a song again with `model` (right-click in the library tab,
    /// #291); its new stems replace the old ones.
    pub fn request_stems(&self, track_id: &str, model: ModelId) -> Result<(), String> {
        if crate::youtube::video_of_track(track_id).is_some() {
            return Err("YouTube songs have no stems".into());
        }
        if !model.available() {
            return Err("this model needs a graphics card".into());
        }
        let mut st = lock(&self.stems.state);
        st.failed.remove(&(track_id.to_string(), model));
        st.requests.retain(|(id, _)| id != track_id);
        st.requests.push_back((track_id.to_string(), model));
        Ok(())
    }
}

/// Peak lanes of a song's stems from point `from` on (hex, like the
/// waveform's lanes), for the coloured deck waves (#244).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StemLanes {
    pub vocals: String,
    pub melody: String,
    pub bass: String,
    pub drums: String,
}

impl Engine {
    /// The stem lanes of a song (by content hash), of the chosen model or
    /// the one that separated it.
    pub(crate) fn stem_lanes(&self, hash: &str, from: usize) -> Option<StemLanes> {
        let store = self.stems.store.as_ref()?;
        let model = store.model_of(hash, self.settings().stems.model)?;
        let w = store.get_waves(hash, model)?;
        let lane = |i: usize| hex::encode(w[i].get(from..).unwrap_or_default());
        Some(StemLanes {
            vocals: lane(0),
            melody: lane(1),
            bass: lane(2),
            drums: lane(3),
        })
    }
}

/// Stems from the cache at the mixer's rate.
fn to_deck_rate(st: [Vec<f32>; store::STORED], from: u32, to: u32) -> StemPcm {
    let [vocals, drums, bass] = st.map(|s| resample_stereo(&s, from, to));
    StemPcm {
        vocals,
        drums,
        bass,
    }
}

/// Starts the stems worker; it ends with the engine.
pub(crate) fn spawn_worker(engine: Weak<Engine>) {
    let decoder = engine.clone();
    let spawned = std::thread::Builder::new()
        .name("stem-decode".into())
        .spawn(move || loop {
            let Some(e) = decoder.upgrade() else { return };
            let worked = e.stem_decode_step();
            drop(e);
            if !worked {
                std::thread::sleep(Duration::from_millis(500));
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("cannot start the stems decoder: {e}");
    }
    let spawned = std::thread::Builder::new()
        .name("stem-separation".into())
        .spawn(move || loop {
            let Some(e) = engine.upgrade() else { return };
            let worked = e.stem_step();
            drop(e);
            if !worked {
                std::thread::sleep(Duration::from_secs(2));
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("cannot start the stems worker: {e}");
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Puts silent stems of `track` (on a deck) into the cache and attaches
    /// them, as the worker does.
    pub(crate) fn give_stems(e: &Arc<Engine>, track: &Track) {
        let hash = crate::waveform::content_hash(&track.path).unwrap();
        let silent = vec![0.0f32; store::RATE as usize];
        e.stems
            .store
            .as_ref()
            .unwrap()
            .put(
                &hash,
                ModelId::Scnet,
                &[silent.clone(), silent.clone(), silent],
                u64::MAX,
            )
            .unwrap();
        assert!(e.stem_decode_step());
        e.attach_stems();
    }
    use crate::decks::tests::{tone, wait_for};
    use crate::decks::DeckError;

    #[test]
    fn the_library_follows_song_by_song_while_the_cache_has_room() {
        let dir = tempfile::tempdir().unwrap();
        let e = Arc::new(Engine::headless(Some(dir.path().join("settings.json"))));
        let [a, b, c] =
            [("a", 2.0), ("b", 2.5), ("c", 3.0)].map(|(id, secs)| tone(dir.path(), id, secs));
        *lock(&e.library) = vec![a.clone(), b.clone(), c.clone()];
        let store = e.stems.store.clone().unwrap();
        let s = StemSettings::default();
        let silent = vec![0.0f32; store::RATE as usize / 10];
        let hash = crate::waveform::content_hash(&a.path).unwrap();
        store
            .put(
                &hash,
                s.model,
                &[silent.clone(), silent.clone(), silent],
                u64::MAX,
            )
            .unwrap();
        // a has stems: b is next, then c once b failed.
        assert_eq!(e.next_library_song(&store, &s).unwrap().0.id, "b");
        lock(&e.stems.state).failed.insert(("b".into(), s.model));
        assert_eq!(e.next_library_song(&store, &s).unwrap().0.id, "c");
        // A full cache stops the library pass (playlist songs keep their room).
        let full = StemSettings {
            cache_gb: 1e-9,
            ..StemSettings::default()
        };
        assert!(e.next_library_song(&store, &full).is_none());
        // Nothing to do: the pass rests for a while.
        assert!(!e.stem_library_step(&store, &full));
        assert!(e.next_library_song(&store, &s).is_none());
    }

    #[test]
    fn stems_of_another_model_are_not_separated_again() {
        let dir = tempfile::tempdir().unwrap();
        let e = Arc::new(Engine::headless(Some(dir.path().join("settings.json"))));
        let a = tone(dir.path(), "a", 2.0);
        *lock(&e.library) = vec![a.clone()];
        e.player.set_playlist(vec![a.clone()]);
        let store = e.stems.store.clone().unwrap();
        let hash = crate::waveform::content_hash(&a.path).unwrap();
        let silent = vec![0.0f32; store::RATE as usize / 10];
        store
            .put(
                &hash,
                ModelId::ScnetLarge,
                &[silent.clone(), silent.clone(), silent],
                u64::MAX,
            )
            .unwrap();
        // The DJ picks SCNet afterwards: the SCNet-large stems still count.
        let s = StemSettings::default();
        assert_eq!(s.model, ModelId::Scnet);
        assert_eq!(store.model_of(&hash, s.model), Some(ModelId::ScnetLarge));
        assert!(e.next_library_song(&store, &s).is_none());
        assert_eq!(e.stem_status().ready, 1);
        // The chosen model wins when both exist.
        assert_eq!(
            store.model_of(&hash, ModelId::ScnetLarge),
            Some(ModelId::ScnetLarge)
        );
    }

    #[test]
    fn cached_stems_reach_the_deck_and_its_buttons() {
        let dir = tempfile::tempdir().unwrap();
        let e = Arc::new(Engine::headless(Some(dir.path().join("settings.json"))));
        let a = tone(dir.path(), "a", 10.0);
        e.player.set_playlist(vec![a.clone()]);
        e.player
            .switch_to(0, crate::player::Transition::Cut)
            .unwrap();
        wait_for(|| !lock(e.player.mixer()).running().is_empty());
        // No stems yet: no buttons, and nothing to mute.
        assert_eq!(e.deck_stems("a"), None);
        assert_eq!(
            e.deck_stem("a", Stem::Vocals, false),
            Err(DeckError::NoStems)
        );
        let yt = crate::youtube::track("aaaaaaaaaaa", Some("A".into()), None, 100.0).id;
        assert_eq!(
            e.deck_stem(&yt, Stem::Vocals, false),
            Err(DeckError::YouTubeStems)
        );

        // Stems in the cache (as the worker stores them) are decoded for
        // the deck, attached by the control loop and shown as buttons.
        let hash = crate::waveform::content_hash(&a.path).unwrap();
        let silent = vec![0.0f32; store::RATE as usize * 2];
        e.stems
            .store
            .as_ref()
            .unwrap()
            .put(
                &hash,
                ModelId::Scnet,
                &[silent.clone(), silent.clone(), silent],
                u64::MAX,
            )
            .unwrap();
        assert_eq!(e.stem_status().ready, 1);
        // The coloured waves come with the waveform once it is complete.
        e.stems
            .store
            .as_ref()
            .unwrap()
            .put_waves(
                &hash,
                ModelId::Scnet,
                &[vec![9; 5], vec![8; 5], vec![7; 5], vec![6; 5]],
            )
            .unwrap();
        e.run_wave_job(&a, true);
        let lanes = e.waveform("a", 2).unwrap().stems.unwrap();
        assert_eq!(
            (lanes.vocals.as_str(), lanes.drums.as_str()),
            ("090909", "060606")
        );
        // Turned off: the worker leaves it alone (and needs no download).
        e.set_stem_settings(StemSettings {
            enabled: false,
            ..Default::default()
        });
        assert!(!e.stem_step());
        assert!(!e.stem_decode_step());
        e.set_stem_settings(StemSettings::default());
        // Cached stems already count before they are decoded (#305).
        assert_eq!(e.deck_stems("a"), Some([true; 4]));
        assert!(e.stem_decode_step(), "decodes the cached stems of the deck");
        assert!(!e.stem_decode_step());
        e.attach_stems();
        assert_eq!(e.deck_stems("a"), Some([true; 4]));
        e.deck_stem("a", Stem::Drums, false).unwrap();
        assert_eq!(e.deck_stems("a"), Some([true, true, true, false]));
        assert_eq!(
            e.wave_decks().now.unwrap().stems,
            Some([true, true, true, false])
        );
        // Settings: the cache limit stays sensible.
        e.set_stem_settings(StemSettings {
            cache_gb: -3.0,
            ..Default::default()
        });
        assert_eq!(e.stem_settings().cache_gb, 0.5);
    }
}
