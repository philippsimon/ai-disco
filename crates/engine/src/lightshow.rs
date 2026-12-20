//! Runs the light show: analyses songs as they are decoded and sends DMX
//! frames at 40 Hz on its own thread (AGENTS.md: never on the UI thread).

use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::analysis::{analyze, Analysis, AnalysisCache, SectionKind};
use crate::decode::Pcm;
use crate::images::{self, EventImage, ImageCue, ImageSettings, Moment};
use crate::library::Track;
use crate::lightplan;
use crate::lights::dmx::{self, DmxSink};
use crate::lights::figures::{self, LightPlan, Selection};
use crate::lights::hue::{self, HueStream};
use crate::lights::show::{self, DeckInput, Flash};
use crate::lights::sound::{self, Detector};
use crate::lights::{presets, LightConfig, Look};
use crate::linein::LineIn;
use crate::lyrics::{self, Lyrics, LyricsCache};
use crate::mixer::Mixer;
use crate::palette::{self, Palette, PaletteCache, PaletteSource};

/// Asks an AI for a palette that fits a song's lyrics (set by the engine,
/// which knows the API key). Runs on a background thread.
pub type PaletteAi = Arc<dyn Fn(&Track, &Lyrics) -> Option<Palette> + Send + Sync>;

pub const FPS: u64 = 40;

/// What the desktop UI shows about the lights.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LightStatus {
    pub looks: Vec<Look>,
    pub bpm: Option<f64>,
    pub section: Option<SectionKind>,
    pub analyzing: Vec<String>,
    pub output_error: Option<String>,
    /// Event image the show uses now (screens show it, lights take its colours).
    pub image: Option<ImageCue>,
    /// Figures shown now (fixture, channel, range names).
    pub figures: Vec<ActiveFigure>,
    /// The AI idea for the current section, if the song has a plan.
    pub idea: Option<String>,
    pub ai_plan: AiPlanState,
    /// Fixtures the plan keeps dark now.
    pub dark: Vec<usize>,
    /// Lyric line being sung now (when synced lyrics are known).
    pub lyric: Option<String>,
    /// Average colour of the show (also without fixtures), for video screens.
    pub color: [f32; 3],
    /// Name of the preset the lights show now (picked, or the pause preset).
    pub preset: Option<String>,
    /// The music pauses and the lights hold their last look.
    pub held: bool,
    /// Looks of the Hue channels (left to right) and the Hue output state.
    pub hue_looks: Vec<Look>,
    /// Every Hue lamp in the same order, with what it shows (for the preview).
    pub hue_lamps: Vec<hue::HueView>,
    pub hue_streaming: bool,
    pub hue_error: Option<String>,
    /// Live effects playing now (blinder, strobeBurst, colourHit, blackout, colour).
    pub live: Vec<&'static str>,
    /// Fog output now (0..1) and whether the rig has a fog or haze machine.
    pub fog: f32,
    pub has_fog: bool,
    /// Looks per pixel of LED bars and matrices, by fixture index.
    pub pixels: std::collections::BTreeMap<usize, Vec<Look>>,
    /// The show follows beats detected live (unanalysed song or line-in).
    pub listening: bool,
    /// Tempo detected live, if any.
    pub live_bpm: Option<f64>,
    /// The audio input for "lights only" runs now.
    pub line_in: bool,
    pub line_in_error: Option<String>,
}

/// A named range that a fixture shows now.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveFigure {
    /// Patch index of the fixture.
    pub index: usize,
    pub fixture: String,
    pub channel: String,
    pub figure: String,
}

/// Whether the playing song has an AI light plan.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase", tag = "state", content = "error")]
pub enum AiPlanState {
    /// Automatic figures (AI plans off, no key or nothing to choose).
    #[default]
    Auto,
    Planning,
    Planned,
    Failed(String),
}

/// Called when a song's analysis is ready, to request an AI light plan.
pub type Planner = Arc<dyn Fn(&Track, Arc<Analysis>) + Send + Sync>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Partial analysis of a song (#229) and the span (seconds) it covers.
pub type Partial = (Arc<Analysis>, (f64, f64));
/// Partial analyses kept at most (songs analysed at the same time).
const KEEP_PARTIALS: usize = 8;
/// A partial analysis drives the lights only while the play position is at
/// least this far inside the part it covers (its last beats are unsure).
const PARTIAL_MARGIN_SECS: f64 = 2.0;

/// Last looks (DMX fixtures, Hue lamps) and figures while music played.
type Held = (Vec<Look>, Vec<Look>, Selection);

pub struct LightShow {
    analyses: Mutex<HashMap<String, Arc<Analysis>>>,
    /// Tempos shown in the library view, by track id (#291).
    bpms: Mutex<HashMap<String, f64>>,
    /// Analyses of the part of a song analysed so far, while its analysis
    /// runs (#229), with the span of the song they cover.
    partials: Mutex<HashMap<String, Partial>>,
    analyzing: Mutex<Vec<String>>,
    cache: Option<AnalysisCache>,
    config: Mutex<LightConfig>,
    /// Bumped when the output changes so the loop reopens it.
    config_gen: Mutex<u64>,
    status: Mutex<LightStatus>,
    flash: Mutex<Option<(Flash, Instant)>>,
    images: Mutex<(Vec<EventImage>, ImageSettings)>,
    /// Genre per loaded track id (image tags can match it).
    genres: Mutex<HashMap<String, String>>,
    /// AI light plans by track id, with the rig hash they were made for.
    plans: Mutex<HashMap<String, (u64, Arc<LightPlan>)>>,
    plan_state: Mutex<HashMap<String, AiPlanState>>,
    planner: Mutex<Option<Planner>>,
    selection: Mutex<Selection>,
    /// Last automatic looks and figures, held while the music pauses.
    held: Mutex<Option<Held>>,
    lyrics: Mutex<HashMap<String, Arc<Lyrics>>>,
    lyrics_cache: Option<LyricsCache>,
    /// Lead track and position of the last frame, to find new lyric lines.
    last_lead: Mutex<Option<(String, f64)>>,
    /// Crowd energy from the webcam and when it was measured.
    crowd: Mutex<Option<(f32, Instant)>>,
    /// Light level while the MC speaks or the microphone is on.
    calm: Mutex<Option<f32>>,
    /// Mixer transition count last seen, to flash on a hard cut (#105).
    seen_transitions: Mutex<u64>,
    /// Palettes from videos or lyrics (songs without one use their seed).
    palettes: Mutex<HashMap<String, Arc<Palette>>>,
    palette_cache: Option<PaletteCache>,
    palette_ai: Mutex<Option<PaletteAi>>,
    /// Songs the AI was asked about in this session (asked once).
    palette_asked: Mutex<HashSet<String>>,
    /// Hue stream and the settings it was opened for.
    hue: Mutex<Option<(crate::lights::hue::HueSettings, Arc<HueStream>)>>,
    hue_opening: Mutex<Option<crate::lights::hue::HueSettings>>,
    /// Lamps that cannot stream, with the bridge they talk to.
    hue_slow: Mutex<Option<(String, Arc<crate::lights::hue_lamps::SlowLamps>)>>,
    /// DMX and Hue looks eased by each lamp's feel, and the time of the last frame.
    smoothed: Mutex<(Vec<Look>, Option<Instant>)>,
    /// Soft change between styles (DMX and Hue looks together).
    style_fade: Mutex<crate::lights::fade::StyleFade>,
    /// Head being aimed by hand while the DJ calibrates a target.
    focus: Mutex<Option<crate::lights::targets::Focus>>,
    /// Live effects, the lead song's tempo and beat phase for snapping, and
    /// the show clock.
    live: Mutex<crate::lights::live::Live>,
    beat: Mutex<(Option<f64>, f64)>,
    clock: Instant,
    /// Photosensitivity flash limit (state across frames).
    flash_limit: Mutex<crate::lights::safety::FlashLimiter>,
    /// Set by [`LightShow::shutdown`]: the loop sends a blackout and stops.
    stop: AtomicBool,
    /// Set by the loop once the blackout went out after `stop`.
    stopped: AtomicBool,
    started: Instant,
    /// Fog duty cycle and the time of the last frame.
    fog: Mutex<(crate::lights::fog::DutyLimiter, Option<Instant>)>,
    /// Rig test: only this fixture is lit until the instant.
    identify: Mutex<Option<(usize, Instant)>>,
    /// Live beat detectors per unanalysed song (with the last fed frame),
    /// and for the line-in.
    detectors: Mutex<HashMap<String, (Detector, usize)>>,
    line_in: Mutex<Option<LineIn>>,
    /// System sound output, heard when a YouTube song's tap is silent (#183).
    loopback: Mutex<Option<LineIn>>,
    /// Channel test: (fixture, channel, DMX value, until).
    channel_test: Mutex<Option<ChannelTest>>,
    /// RDM: what was found, and jobs for the output loop.
    rdm: Mutex<(
        crate::lights::rdm::RdmState,
        VecDeque<crate::lights::rdm::Job>,
    )>,
}

/// A channel under test (see `LightShow::test_channel`).
#[derive(Debug, Clone, Copy)]
struct ChannelTest {
    fixture: usize,
    channel: usize,
    value: u8,
    until: Instant,
}

/// Track id the line-in plays under in the show.
pub const LINE_IN: &str = "line-in";

/// How long a lyric keyword flash lasts.
const LYRIC_FLASH_SECS: f64 = 1.5;
/// A hard-cut transition flashes the lights this long.
const CUT_FLASH_SECS: f64 = 0.6;

impl LightShow {
    /// `cache_dir` holds analyses; lyrics go into its sibling `lyrics`.
    pub fn new(config: LightConfig, cache_dir: Option<PathBuf>) -> Arc<Self> {
        let config_dir = cache_dir.as_deref().and_then(|d| d.parent());
        let lyrics_cache = config_dir.map(|d| LyricsCache::new(d.join("lyrics")));
        let palette_cache = config_dir.map(|d| PaletteCache::new(d.join("palettes")));
        Arc::new(Self {
            palettes: Mutex::new(HashMap::new()),
            palette_cache,
            palette_ai: Mutex::new(None),
            palette_asked: Mutex::new(HashSet::new()),
            hue: Mutex::new(None),
            hue_opening: Mutex::new(None),
            hue_slow: Mutex::new(None),
            smoothed: Mutex::new((Vec::new(), None)),
            style_fade: Mutex::new(Default::default()),
            focus: Mutex::new(None),
            live: Mutex::new(Default::default()),
            beat: Mutex::new((None, 0.0)),
            clock: Instant::now(),
            flash_limit: Mutex::new(Default::default()),
            stop: AtomicBool::new(false),
            stopped: AtomicBool::new(false),
            started: Instant::now(),
            fog: Mutex::new(Default::default()),
            identify: Mutex::new(None),
            channel_test: Mutex::new(None),
            rdm: Mutex::new(Default::default()),
            detectors: Mutex::new(HashMap::new()),
            partials: Mutex::new(HashMap::new()),
            line_in: Mutex::new(None),
            loopback: Mutex::new(None),
            lyrics: Mutex::new(HashMap::new()),
            lyrics_cache,
            last_lead: Mutex::new(None),
            crowd: Mutex::new(None),
            calm: Mutex::new(None),
            seen_transitions: Mutex::new(0),
            analyses: Mutex::new(HashMap::new()),
            bpms: Mutex::new(HashMap::new()),
            analyzing: Mutex::new(Vec::new()),
            cache: cache_dir.map(AnalysisCache::new),
            config: Mutex::new(config),
            config_gen: Mutex::new(0),
            status: Mutex::new(LightStatus::default()),
            flash: Mutex::new(None),
            images: Mutex::new((Vec::new(), ImageSettings::default())),
            genres: Mutex::new(HashMap::new()),
            plans: Mutex::new(HashMap::new()),
            plan_state: Mutex::new(HashMap::new()),
            planner: Mutex::new(None),
            selection: Mutex::new(Selection::default()),
            held: Mutex::new(None),
        })
    }

    /// Sets the hook that requests AI light plans.
    pub fn set_planner(&self, p: Planner) {
        *lock(&self.planner) = Some(p);
    }

    fn request_plan(&self, track: &Track, a: Arc<Analysis>) {
        let p = lock(&self.planner).clone();
        if let Some(p) = p {
            p(track, a);
        }
    }

    /// The plan for a track if it was made for the given rig.
    pub fn plan(&self, track_id: &str, rig: u64) -> Option<Arc<LightPlan>> {
        lock(&self.plans)
            .get(track_id)
            .filter(|(h, _)| *h == rig)
            .map(|(_, p)| p.clone())
    }

    pub fn set_plan(&self, track_id: &str, rig: u64, plan: LightPlan) {
        lock(&self.plans).insert(track_id.to_string(), (rig, Arc::new(plan)));
        self.set_plan_state(track_id, AiPlanState::Planned);
    }

    pub fn plan_state(&self, track_id: &str) -> AiPlanState {
        lock(&self.plan_state)
            .get(track_id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn set_plan_state(&self, track_id: &str, s: AiPlanState) {
        lock(&self.plan_state).insert(track_id.to_string(), s);
    }

    pub fn config(&self) -> LightConfig {
        lock(&self.config).clone()
    }

    pub fn set_config(&self, c: LightConfig) {
        let output_changed = lock(&self.config).output != c.output;
        *lock(&self.config) = c;
        if output_changed {
            *lock(&self.config_gen) += 1;
        }
    }

    pub fn status(&self) -> LightStatus {
        let mut s = lock(&self.status).clone();
        s.analyzing = lock(&self.analyzing).clone();
        s
    }

    /// All analyses so far (for AI playlist planning).
    pub fn analyses(&self) -> HashMap<String, Arc<Analysis>> {
        lock(&self.analyses).clone()
    }

    pub fn analysis(&self, track_id: &str) -> Option<Arc<Analysis>> {
        lock(&self.analyses).get(track_id).cloned()
    }

    /// The song's analysis from memory or the analysis cache, without
    /// decoding. `None` if the song was never analysed.
    pub fn cached_analysis(&self, track: &Track) -> Option<Arc<Analysis>> {
        if let Some(a) = self.analysis(&track.id) {
            return Some(a);
        }
        let a = Arc::new(self.cache.as_ref()?.get(&track.path)?);
        lock(&self.analyses).insert(track.id.clone(), a.clone());
        Some(a)
    }

    /// Tempo of an analysed song for the library view (#291), from memory
    /// or the analysis cache, without keeping the whole analysis in memory.
    pub fn cached_bpm(&self, track: &Track) -> Option<f64> {
        if let Some(bpm) = lock(&self.bpms).get(&track.id) {
            return Some(*bpm);
        }
        let bpm = match self.analysis(&track.id) {
            Some(a) => a.display_bpm(),
            None => self.cache.as_ref()?.get(&track.path)?.display_bpm(),
        }?;
        let bpm = (bpm * 10.0).round() / 10.0;
        lock(&self.bpms).insert(track.id.clone(), bpm);
        Some(bpm)
    }

    /// True when the song's analysis is in memory or on disk.
    pub fn has_analysis(&self, track: &Track) -> bool {
        lock(&self.analyses).contains_key(&track.id)
            || self.cache.as_ref().is_some_and(|c| c.has(&track.path))
    }

    /// True while the show listens to the system's sound output for a
    /// YouTube song whose tap is silent (#183).
    pub fn loopback_active(&self) -> bool {
        lock(&self.loopback).is_some()
    }

    /// Offers the analysis of the part of a song analysed so far (#229);
    /// `covered` is the span of the song (seconds) it heard. Ignored once
    /// the song's full analysis is known.
    pub fn offer_partial(&self, track_id: &str, a: Analysis, covered: (f64, f64)) {
        if lock(&self.analyses).contains_key(track_id) {
            return;
        }
        let mut p = lock(&self.partials);
        if p.len() >= KEEP_PARTIALS && !p.contains_key(track_id) {
            p.clear();
        }
        p.insert(track_id.to_string(), (Arc::new(a), covered));
    }

    /// The partial analysis of a song still being analysed (#229).
    pub fn partial(&self, track_id: &str) -> Option<Partial> {
        lock(&self.partials).get(track_id).cloned()
    }

    /// Forgets the partial analysis of a song (its full one is there, or
    /// its analysis stopped and its samples were dropped).
    pub fn drop_partial(&self, track_id: &str) {
        lock(&self.partials).remove(track_id);
    }

    /// True while the show analyses the song after it was loaded.
    pub fn is_analyzing(&self, track_id: &str) -> bool {
        lock(&self.analyzing).iter().any(|id| id == track_id)
    }

    /// Stores an analysis made in the background (#180) on disk; `keep`
    /// also holds it in memory (songs of the playlist).
    pub fn store_analysis(&self, track: &Track, a: Analysis, keep: bool) {
        if let Some(c) = &self.cache {
            c.put(&track.path, &a);
        }
        if keep || self.cache.is_none() {
            lock(&self.analyses)
                .entry(track.id.clone())
                .or_insert(Arc::new(a));
        }
        self.drop_partial(&track.id);
    }

    /// Sets the event images the show picks from.
    pub fn set_images(&self, list: Vec<EventImage>, settings: ImageSettings) {
        *lock(&self.images) = (list, settings);
    }

    /// Triggers a colour flash (e.g. lyric keyword) that fades over `secs`.
    pub fn flash(&self, hue: f32, secs: f64) {
        *lock(&self.flash) = Some((
            Flash { hue, strength: 1.0 },
            Instant::now() + Duration::from_secs_f64(secs),
        ));
    }

    /// Aims one head by hand while the DJ calibrates a target (`None` ends it).
    pub fn set_focus(&self, focus: Option<crate::lights::targets::Focus>) {
        *lock(&self.focus) = focus;
    }

    /// Triggers a live effect, snapped to the beat of the lead song.
    pub fn live(&self, fx: crate::lights::live::LiveFx) {
        let (bpm, phase) = *lock(&self.beat);
        let now = self.clock.elapsed().as_secs_f64();
        lock(&self.live).trigger(fx, now, bpm, phase);
    }

    /// Dims the show to `level` (e.g. during an announcement); None = full.
    pub fn set_calm(&self, level: Option<f32>) {
        *lock(&self.calm) = level.map(|l| l.clamp(0.0, 1.0));
    }

    /// Crowd energy 0..1 from the webcam; `None` switches the effect off.
    pub fn set_crowd(&self, energy: Option<f32>) {
        *lock(&self.crowd) = energy.map(|e| (e, Instant::now()));
    }

    /// Synced lyrics of a track, if already known.
    pub fn lyrics(&self, track_id: &str) -> Option<Arc<Lyrics>> {
        lock(&self.lyrics).get(track_id).cloned()
    }

    /// Sets a track's lyrics (e.g. tests or a manual import).
    /// Lyrics from another source (a YouTube video's subtitles, #221): used
    /// only while the song has none, and cached like LRCLIB's.
    pub fn offer_lyrics(&self, track: &Track, l: Lyrics) -> bool {
        if l.lines.is_empty() || lyrics::read_lrc(track).is_some() {
            return false;
        }
        {
            let mut all = lock(&self.lyrics);
            if all.get(&track.id).is_some_and(|x| !x.lines.is_empty()) {
                return false;
            }
            all.insert(track.id.clone(), Arc::new(l.clone()));
        }
        if let Some(c) = &self.lyrics_cache {
            c.put(&track.id, &l);
        }
        true
    }

    pub fn set_lyrics(&self, track_id: &str, l: Lyrics) {
        lock(&self.lyrics).insert(track_id.to_string(), Arc::new(l));
    }

    pub fn set_palette_ai(&self, ai: PaletteAi) {
        *lock(&self.palette_ai) = Some(ai);
    }

    /// Whether the settings allow palettes from this source.
    fn palette_allowed(&self, source: PaletteSource) -> bool {
        let cfg = lock(&self.config);
        match source {
            PaletteSource::Lights => true,
            PaletteSource::Lyrics => cfg.palette.from_lyrics,
            PaletteSource::Video => cfg.palette.from_video,
            // Image colours apply only while the image is shown (`frame`),
            // they are never a song's palette.
            PaletteSource::Image => false,
        }
    }

    /// The song's colours: from its video or lyrics when known and allowed,
    /// otherwise the light show's own colours for it.
    pub fn palette(&self, track_id: &str) -> Arc<Palette> {
        lock(&self.palettes)
            .get(track_id)
            .filter(|p| self.palette_allowed(p.source))
            .cloned()
            .unwrap_or_else(|| Arc::new(palette::from_seed(seed(track_id))))
    }

    /// Takes a palette from a screen (video) or the AI (lyrics) when the
    /// settings allow it and the song has none from a better source yet.
    /// Returns whether it was taken.
    pub fn offer_palette(&self, track_id: &str, p: Palette) -> bool {
        if !self.palette_allowed(p.source) {
            return false;
        }
        let mut all = lock(&self.palettes);
        if all.get(track_id).is_some_and(|old| old.source >= p.source) {
            return false;
        }
        if let Some(c) = &self.palette_cache {
            c.put(track_id, &p);
        }
        all.insert(track_id.to_string(), Arc::new(p));
        true
    }

    /// Asks the AI for colours from the lyrics in the background, once.
    fn ask_palette_ai(self: &Arc<Self>, track: &Track, l: &Lyrics) {
        if l.lines.is_empty()
            || !self.palette_allowed(PaletteSource::Lyrics)
            || lock(&self.palettes)
                .get(&track.id)
                .is_some_and(|p| p.source >= PaletteSource::Lyrics)
            || !lock(&self.palette_asked).insert(track.id.clone())
        {
            return;
        }
        let Some(ai) = lock(&self.palette_ai).clone() else {
            return;
        };
        let me = self.clone();
        let track = track.clone();
        let l = l.clone();
        let _ = std::thread::Builder::new()
            .name("palette".into())
            .spawn(move || {
                if let Some(p) = ai(&track, &l) {
                    me.offer_palette(&track.id, p);
                }
            });
    }

    /// Loads synced lyrics: the song's own `.lrc` file first (also with
    /// online lookups off), else the cache or LRCLIB in the background.
    fn load_lyrics(self: &Arc<Self>, track: &Track) {
        if lock(&self.lyrics).contains_key(&track.id) {
            return;
        }
        if let Some(l) = lyrics::read_lrc(track) {
            self.ask_palette_ai(track, &l);
            self.set_lyrics(&track.id, l);
            return;
        }
        if !lock(&self.config).lyrics.enabled {
            return;
        }
        if let Some(l) = self.lyrics_cache.as_ref().and_then(|c| c.get(&track.id)) {
            self.ask_palette_ai(track, &l);
            self.set_lyrics(&track.id, l);
            return;
        }
        // Mark as known (empty) while fetching so it is fetched only once.
        self.set_lyrics(&track.id, Lyrics::default());
        let me = self.clone();
        let track = track.clone();
        let _ =
            std::thread::Builder::new()
                .name("lyrics".into())
                .spawn(move || match lyrics::fetch(&track) {
                    // Subtitles that arrived meanwhile are kept (#221).
                    Ok(l)
                        if l.lines.is_empty()
                            && lock(&me.lyrics)
                                .get(&track.id)
                                .is_some_and(|x| !x.lines.is_empty()) => {}
                    Ok(l) => {
                        if let Some(c) = &me.lyrics_cache {
                            c.put(&track.id, &l);
                        }
                        me.ask_palette_ai(&track, &l);
                        me.set_lyrics(&track.id, l);
                    }
                    Err(e) => {
                        tracing::info!("no lyrics for {}: {e}", track.title);
                        // Try again next time the song is loaded.
                        lock(&me.lyrics).remove(&track.id);
                    }
                });
    }

    /// Prepares a song without decoding it: loads its lyrics and, if its
    /// analysis is known or cached, requests its light plan. False if the
    /// song still has to be decoded and analysed (`track_loaded`).
    pub fn prepare_track(self: &Arc<Self>, track: &Track) -> bool {
        self.load_lyrics(track);
        if let Some(a) = self.analysis(&track.id) {
            self.request_plan(track, a);
            return true;
        }
        let Some(a) = self.cache.as_ref().and_then(|c| c.get(&track.path)) else {
            return false;
        };
        let a = Arc::new(a);
        lock(&self.analyses).insert(track.id.clone(), a.clone());
        self.request_plan(track, a);
        true
    }

    /// Rig test: lights only fixture `index` for `secs`; `None` ends it.
    /// RDM state with a fresh auto-patch plan for the current rig.
    pub fn rdm_status(&self) -> crate::lights::rdm::RdmState {
        let mut st = lock(&self.rdm).0.clone();
        if !st.busy {
            st.proposals = self.rdm_plan(&st.devices);
        }
        st
    }

    /// Plan for found devices: DJ's own types first, then the built-in ones.
    pub fn rdm_plan(
        &self,
        devices: &[crate::lights::rdm::Device],
    ) -> Vec<crate::lights::rdm::Proposal> {
        let cfg = self.config();
        let mut profiles = cfg.profiles.clone();
        profiles.extend(
            crate::lights::builtin_profiles()
                .into_iter()
                .filter(|b| !cfg.profiles.iter().any(|o| o.name == b.name)),
        );
        crate::lights::rdm::plan(devices, &cfg.patch, &profiles)
    }

    /// Queues RDM work; the output loop runs it between frames.
    pub fn rdm_queue(&self, job: crate::lights::rdm::Job) {
        let mut r = lock(&self.rdm);
        r.0.busy = true;
        r.1.push_back(job);
    }

    /// Runs the next queued RDM job on the output (DMX pauses meanwhile).
    fn run_rdm(&self, sink: Option<&mut Box<dyn DmxSink>>) {
        let (job, mut state) = {
            let mut r = lock(&self.rdm);
            let Some(job) = r.1.pop_front() else {
                return;
            };
            (job, r.0.clone())
        };
        match sink.and_then(|s| s.rdm()) {
            Some(port) => {
                state.unsupported = false;
                crate::lights::rdm::run(port, &job, &mut state);
            }
            None => {
                state.unsupported = true;
                state.error = None;
            }
        }
        let mut r = lock(&self.rdm);
        state.busy = !r.1.is_empty();
        r.0 = state;
    }

    pub fn identify(&self, index: Option<usize>, secs: Duration) {
        *lock(&self.identify) = index.map(|i| (i, Instant::now() + secs));
    }

    /// Channel test: sends `value` to one channel of fixture `index` for
    /// `secs` (the fixture is lit like in the rig test, so its lamp opens);
    /// `None` ends it. Sliders call it again on every move.
    pub fn test_channel(&self, test: Option<(usize, usize, u8)>, secs: Duration) {
        *lock(&self.channel_test) = test.map(|(fixture, channel, value)| ChannelTest {
            fixture,
            channel,
            value,
            until: Instant::now() + secs,
        });
        if let Some((i, _, _)) = test {
            self.identify(Some(i), secs);
        } else {
            self.identify(None, secs);
        }
    }

    /// Puts the tested channel's value into the frame.
    fn apply_channel_test(&self, patch: &[crate::lights::PatchedFixture], u: &mut dmx::Universes) {
        let test = *lock(&self.channel_test);
        let Some(t) = test.filter(|t| Instant::now() < t.until) else {
            return;
        };
        let Some(f) = patch.get(t.fixture).filter(|f| f.fits()) else {
            return;
        };
        if t.channel < f.profile.channels.len() {
            u.entry(f.universe).or_insert([0u8; 512])[f.address as usize - 1 + t.channel] = t.value;
        }
    }

    /// The fixture the rig test lights now.
    pub fn identifying(&self) -> Option<usize> {
        match *lock(&self.identify) {
            Some((i, until)) if Instant::now() < until => Some(i),
            _ => None,
        }
    }

    /// Replaces the show with the rig test while it runs.
    fn identify_looks(&self, looks: Vec<Look>) -> Vec<Look> {
        let Some(index) = self.identifying() else {
            return looks;
        };
        let n = lock(&self.config).patch.len().max(looks.len());
        (0..n)
            .map(|i| {
                if i == index {
                    Look {
                        dimmer: 1.0,
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        w: 1.0,
                        pan: 0.5,
                        tilt: 0.5,
                        ..Look::default()
                    }
                } else {
                    Look::default()
                }
            })
            .collect()
    }

    /// Analyses a decoded track in the background (or loads it from cache)
    /// and looks up its lyrics.
    pub fn track_loaded(self: &Arc<Self>, track: &Track, pcm: Arc<Pcm>) {
        if let Some(g) = &track.genre {
            lock(&self.genres).insert(track.id.clone(), g.clone());
        }
        if let Some(p) = self.palette_cache.as_ref().and_then(|c| c.get(&track.id)) {
            lock(&self.palettes)
                .entry(track.id.clone())
                .or_insert(Arc::new(p));
        }
        self.load_lyrics(track);
        if let Some(a) = self.analysis(&track.id) {
            self.request_plan(track, a);
            return;
        }
        if lock(&self.analyzing).contains(&track.id) {
            return;
        }
        if let Some(a) = self.cache.as_ref().and_then(|c| c.get(&track.path)) {
            let a = Arc::new(a);
            lock(&self.analyses).insert(track.id.clone(), a.clone());
            self.request_plan(track, a);
            return;
        }
        // A YouTube song's deck is silence: its webview analyses it (#183).
        if crate::youtube::is_youtube(track) {
            return;
        }
        lock(&self.analyzing).push(track.id.clone());
        let me = self.clone();
        let track = track.clone();
        std::thread::Builder::new()
            .name("analysis".into())
            .spawn(move || {
                let a = analyze(&pcm);
                if let Some(c) = &me.cache {
                    c.put(&track.path, &a);
                }
                let a = Arc::new(a);
                lock(&me.analyses).insert(track.id.clone(), a.clone());
                me.drop_partial(&track.id);
                lock(&me.analyzing).retain(|id| id != &track.id);
                me.request_plan(&track, a);
            })
            .expect("spawn analysis");
    }

    /// Computes the current looks for the given mixer state.
    pub fn frame(&self, mixer: &Mixer) -> Vec<Look> {
        let cfg = lock(&self.config).clone();
        let mut audible = mixer.audible();
        let mut analyses = lock(&self.analyses).clone();
        let paused = mixer.paused;
        // Songs still being analysed play from the part analysed so far
        // while their position lies inside it (#229).
        let mut partial = HashSet::new();
        {
            let partials = lock(&self.partials);
            for (id, t, _) in &audible {
                if analyses.contains_key(id) {
                    continue;
                }
                if let Some((a, (from, to))) = partials.get(id) {
                    if *t >= *from && *t <= to - PARTIAL_MARGIN_SECS {
                        analyses.insert(id.clone(), a.clone());
                        partial.insert(id.clone());
                    }
                }
            }
        }
        let listen = self.listen(&cfg, mixer, &mut audible, &mut analyses, &partial);
        let (image_list, image_settings) = lock(&self.images).clone();
        let genres = lock(&self.genres).clone();
        // Image per deck: chosen per song section, so it changes with the music.
        let cues: Vec<Option<ImageCue>> = audible
            .iter()
            .map(|(id, t, _)| {
                let a = analyses.get(id)?;
                let index = a
                    .sections
                    .iter()
                    .position(|s| *t >= s.start && *t < s.end)?;
                images::choose(
                    &image_list,
                    &Moment {
                        track_id: id,
                        section_index: index,
                        section: a.sections[index].kind,
                        energy: a.energy_at(*t),
                        genre: genres.get(id).map(String::as_str),
                    },
                )
            })
            .collect();
        let palettes: Vec<Arc<Palette>> = audible
            .iter()
            .zip(&cues)
            .map(|((id, _, _), cue)| {
                // The logo on screen colours the lights while it is shown.
                cue.as_ref()
                    .filter(|_| image_settings.light_colors)
                    .and_then(|c| image_list.iter().find(|i| i.id == c.id))
                    .and_then(EventImage::palette)
                    .map(Arc::new)
                    .unwrap_or_else(|| self.palette(id))
            })
            .collect();
        let rig = lightplan::rig_hash(&cfg.patch);
        let plans: Vec<Option<Arc<LightPlan>>> = audible
            .iter()
            .map(|(id, _, _)| cfg.show.ai_plans.then(|| self.plan(id, rig)).flatten())
            .collect();
        let decks: Vec<DeckInput> = audible
            .iter()
            .zip(&palettes)
            .zip(&plans)
            .map(|(((id, time, gain), p), plan)| DeckInput {
                analysis: analyses.get(id).map(|a| a.as_ref()),
                time: *time,
                gain: if paused { 0.0 } else { *gain },
                seed: seed(id),
                palette: (p.source != PaletteSource::Lights).then_some(p.as_ref()),
                look: crate::lights::looks::planned(
                    plan.as_deref(),
                    analyses.get(id).map(|a| a.as_ref()),
                    *time,
                ),
            })
            .collect();
        let lyric = self.lyric_cue(&cfg, audible.first().map(|(id, t, _)| (id.as_str(), *t)));
        {
            let mut seen = lock(&self.seen_transitions);
            if *seen != mixer.transitions {
                *seen = mixer.transitions;
                if mixer.last_style == crate::mixer::TransitionStyle::Cut {
                    // A hard cut hits with a white-ish flash.
                    self.flash(0.0, CUT_FLASH_SECS);
                }
            }
        }
        let flash = {
            let mut f = lock(&self.flash);
            match *f {
                Some((fl, until)) if until > Instant::now() => {
                    let left = until.duration_since(Instant::now()).as_secs_f32();
                    Some(Flash {
                        strength: (left / 0.6).min(1.0),
                        ..fl
                    })
                }
                _ => {
                    *f = None;
                    None
                }
            }
        };
        // At least four virtual fixtures so screens get colours without lights.
        // Hue lamps play after the DMX fixtures, in their groups.
        let hue_fixtures = hue::fixtures(&cfg.hue);
        let all: Vec<_> = cfg.patch.iter().cloned().chain(hue_fixtures).collect();
        let slots = crate::lights::groups::slots(&all, &cfg.groups, all.len().max(4));
        let mut looks = show::render_slots(&slots, &decks, flash, &cfg.show);
        let color = crate::video::average_color(&looks);
        let mut hue_looks: Vec<Look> = looks[cfg.patch.len()..all.len()].to_vec();
        looks.truncate(cfg.patch.len());
        let crowd = match *lock(&self.crowd) {
            Some((e, at)) if at.elapsed() < crate::mood::STALE => Some(e),
            _ => None,
        };
        if let Some(e) = crowd {
            let k = crate::mood::light_scale(e);
            for l in looks.iter_mut().chain(hue_looks.iter_mut()) {
                l.dimmer *= k;
            }
        }
        if let Some((crate::mixer::TransitionStyle::Brake, t)) = mixer.fade_state() {
            // The lights wind down with the turntable brake.
            let k = (t / 0.3).clamp(0.0, 1.0);
            let k = 1.0 - 0.8 * k * (1.0 - ((t - 0.3) / 0.1).clamp(0.0, 1.0));
            for l in &mut looks {
                l.dimmer *= k;
                l.strobe = 0.0;
            }
        }
        if let Some(k) = *lock(&self.calm) {
            for l in &mut looks {
                l.dimmer *= k;
                l.strobe = 0.0;
            }
        }
        // Targets: the DJ's, else the one the lead song's plan names.
        let target = if cfg.show.target.trim().is_empty() {
            audible
                .iter()
                .zip(&plans)
                .filter(|((_, _, g), _)| *g > 0.0)
                .max_by(|a, b| a.0 .2.total_cmp(&b.0 .2))
                .and_then(|((id, t, _), plan)| {
                    let kind = analyses.get(id)?.section_at(*t)?.kind;
                    Some(plan.as_ref()?.section(kind)?.target.clone())
                })
                .unwrap_or_default()
        } else {
            cfg.show.target.clone()
        };
        let now = audible.first().map(|(_, t, _)| *t).unwrap_or(0.0);
        crate::lights::targets::aim(&cfg.patch, &mut looks, &target, now, 1.0);
        crate::lights::targets::apply_focus(&mut looks, *lock(&self.focus));
        // Figures switch hard: the most audible song chooses them.
        let lead = audible
            .iter()
            .filter(|(_, _, g)| *g > 0.0)
            .max_by(|a, b| a.2.total_cmp(&b.2))
            .or(audible.first());
        let sel = match lead {
            Some((id, t, _)) => {
                let plan = cfg.show.ai_plans.then(|| self.plan(id, rig)).flatten();
                figures::select(
                    &cfg.patch,
                    &cfg.groups,
                    plan.as_deref(),
                    analyses.get(id).map(|a| a.as_ref()),
                    *t,
                    seed(id),
                )
            }
            None => Selection::default(),
        };
        // A picked preset, or the pause preset, replaces the show. Without a
        // pause preset the lights hold their last look while the music pauses.
        // Sound heard on the line-in counts as music, also while the app pauses.
        let line_in_plays = audible.iter().any(|(id, _, _)| id == LINE_IN);
        let music_paused = !line_in_plays && (paused || !audible.iter().any(|(_, _, g)| *g > 0.0));
        let preset = presets::current(&cfg.show.presets, cfg.show.active_preset, music_paused);
        let mut held = false;
        // Hue lamps take the preset or hold their look as well.
        let (mut looks, mut hue_looks, sel, color) = {
            let mut last = lock(&self.held);
            match (preset, last.as_ref()) {
                (Some(p), _) => {
                    let (mut l, s) = p.apply(&all, all.len());
                    for x in &mut l {
                        x.dimmer = (x.dimmer * cfg.show.master).clamp(0.0, 1.0);
                    }
                    let h = l.split_off(cfg.patch.len());
                    let c = crate::video::average_color(&[p.look()]);
                    (l, h, s, c)
                }
                (None, Some((l, h, s)))
                    if music_paused && l.len() == cfg.patch.len() && h.len() == hue_looks.len() =>
                {
                    held = true;
                    (l.clone(), h.clone(), s.clone(), lock(&self.status).color)
                }
                _ => {
                    // Only music sets the look to hold (before the first song
                    // the show stays live, e.g. for flashes).
                    if !music_paused {
                        *last = Some((looks.clone(), hue_looks.clone(), sel.clone()));
                    }
                    (looks, hue_looks, sel, color)
                }
            }
        };
        let now = self.clock.elapsed().as_secs_f64();
        // A new style blends in (moving heads cannot jump), DMX and Hue together.
        {
            let bpm = lead.and_then(|(id, t, _)| Some(analyses.get(id)?.tempo_at(*t)));
            let n = looks.len();
            let mut both: Vec<Look> = looks.iter().chain(hue_looks.iter()).copied().collect();
            lock(&self.style_fade).apply(&cfg.show.look, now, bpm, &mut both);
            hue_looks = both.split_off(n);
            looks = both;
        }
        // Each lamp follows by its feel: in time (spots) or slowly (washes);
        // Hue lamps react with a delay, so they ease by default.
        let hue_looks = {
            let mut sm = lock(&self.smoothed);
            let at = Instant::now();
            let dt =
                sm.1.map_or(0.0, |t| at.duration_since(t).as_secs_f32().min(1.0));
            sm.1 = Some(at);
            let n = looks.len();
            let feels: Vec<f32> = cfg
                .patch
                .iter()
                .map(|f| f.feel())
                .chain(crate::lights::hue_lamps::feels(&cfg.hue))
                .collect();
            let both: Vec<Look> = looks.iter().chain(hue_looks.iter()).copied().collect();
            crate::lights::feel::smooth(&mut sm.0, &both, dt, &feels);
            let mut out = sm.0.clone();
            looks = out.drain(..n).collect();
            for (l, cap) in out.iter_mut().zip(crate::lights::hue_lamps::caps(&cfg.hue)) {
                l.dimmer *= cap;
            }
            out
        };
        // Live effects from the DJ, on top of everything.
        let live_now = {
            let mut live = lock(&self.live);
            live.apply(&mut looks, now, cfg.show.strobe_allowed);
            live.active(now)
        };
        crate::lights::safety::apply_zones(&cfg.patch, &mut looks);
        // The DJ's brightness limit per lamp, over everything.
        for (l, f) in looks.iter_mut().zip(&cfg.patch) {
            l.dimmer *= f.level_cap();
        }
        if cfg.show.photosensitive {
            let now = self.started.elapsed().as_secs_f64();
            lock(&self.flash_limit).apply(&mut looks, now);
        }
        // Pixel bars and matrices: one look per pixel.
        let mut sel = sel;
        if cfg.patch.iter().any(|f| f.profile.cells() > 0) {
            let a = lead.and_then(|(id, t, _)| Some((analyses.get(id)?, *t)));
            let moment = crate::lights::pixels::Moment {
                time: self.started.elapsed().as_secs_f64(),
                beat: a.and_then(|(a, t)| a.beat_at(t)),
                energy: a.map_or(0.0, |(a, t)| a.energy_at(t)),
                section: a.and_then(|(a, t)| a.section_at(t)).map(|s| s.kind),
            };
            sel.pixels = crate::lights::pixels::render(&cfg.patch, &looks, &cfg.pixels, &moment);
        }
        let has_fog = cfg.patch.iter().any(crate::lights::fog::is_fog);
        let fog = {
            let wanted = match lead {
                Some((id, t, _)) if has_fog && !paused && preset.is_none() => {
                    let beams = cfg.patch.iter().any(crate::lights::fog::is_beam);
                    crate::lights::fog::level(
                        analyses.get(id).map(|a| a.as_ref()),
                        *t,
                        &cfg.fog,
                        beams,
                    )
                }
                _ => 0.0,
            };
            let mut f = lock(&self.fog);
            let now = Instant::now();
            let dt =
                f.1.map_or(0.0, |at| now.duration_since(at).as_secs_f32().min(1.0));
            f.1 = Some(now);
            f.0.apply(wanted, dt, cfg.fog.max_duty)
        };
        for (l, f) in looks.iter_mut().zip(&cfg.patch) {
            if crate::lights::fog::is_fog(f) {
                *l = Look {
                    fog,
                    ..Default::default()
                };
            }
        }
        let active = active_figures(&cfg.patch, &sel);
        let plan_state = match lead {
            Some((id, _, _)) if cfg.show.ai_plans => lock(&self.plan_state)
                .get(id)
                .cloned()
                .filter(|s| *s != AiPlanState::Planned || self.plan(id, rig).is_some())
                .unwrap_or_default(),
            _ => AiPlanState::Auto,
        };
        let mut st = lock(&self.status);
        st.looks = looks.clone();
        st.image = if paused {
            None
        } else {
            cues.into_iter().next().flatten()
        };
        st.bpm = lead.and_then(|(id, t, _)| Some(analyses.get(id)?.tempo_at(*t)));
        st.section = lead
            .and_then(|(id, t, _)| analyses.get(id).and_then(|a| a.section_at(*t)))
            .map(|s| s.kind);
        st.figures = active;
        st.idea = sel.idea.clone();
        st.dark = sel.dark.iter().copied().collect();
        st.ai_plan = plan_state;
        st.lyric = lyric;
        st.color = color;
        st.preset = preset.map(|p| p.name.clone());
        st.held = held;
        st.hue_lamps = hue::views(&cfg.hue)
            .into_iter()
            .zip(&hue_looks)
            .map(|(mut v, l)| {
                v.look = crate::lights::hue_lamps::as_lamp_sees(l, v.kind);
                v
            })
            .collect();
        st.hue_looks = hue_looks;
        st.live = live_now;
        st.fog = fog;
        st.has_fog = has_fog;
        st.pixels = sel.pixels.clone();
        st.listening = listen.0.is_some();
        st.live_bpm = listen.0;
        st.line_in = listen.1;
        st.line_in_error = listen.2;
        drop(st);
        *lock(&self.selection) = sel;
        // Tempo and beat phase of the lead song, for snapping live hits.
        *lock(&self.beat) = match lead.and_then(|(id, t, _)| Some((analyses.get(id)?, *t))) {
            Some((a, t)) if !paused => (Some(a.tempo_at(t)), a.beat_at(t).map_or(0.0, |b| b.1)),
            _ => (None, 0.0),
        };
        looks
    }

    /// Sound-to-light: songs without an analysis follow beats detected in
    /// their audio, and with nothing playing the line-in drives the show.
    /// Swaps in rolling analyses (with the time at [`sound::NOW`]). Returns
    /// the live tempo, whether the line-in runs and its error.
    fn listen(
        &self,
        cfg: &LightConfig,
        mixer: &Mixer,
        audible: &mut Vec<(String, f64, f32)>,
        analyses: &mut HashMap<String, Arc<Analysis>>,
        partial: &HashSet<String>,
    ) -> (Option<f64>, bool, Option<String>) {
        let mut det = lock(&self.detectors);
        let mut bpm = None;
        let mut wants_loopback = false;
        if cfg.sound.fallback {
            for (id, t, _) in audible.iter_mut() {
                // A song playing from its partial analysis still feeds its
                // detector, which takes over when the song plays past it.
                let partial = partial.contains(id.as_str());
                if analyses.contains_key(id.as_str()) && !partial {
                    continue;
                }
                // YouTube songs: samples tapped in their webview, or the
                // system's sound output when the tap stays silent (#183).
                if crate::youtube::video_of_track(id).is_some() {
                    let heard = crate::youtube::take_live(id).or_else(|| {
                        if !crate::youtube::loopback_allowed() || !crate::youtube::tap_missing(id) {
                            return None;
                        }
                        wants_loopback = true;
                        let mut lb = lock(&self.loopback);
                        let l = lb.get_or_insert_with(|| LineIn::start(crate::linein::LOOPBACK));
                        (l.rate() > 0).then(|| (l.rate(), l.take()))
                    });
                    let Some((rate, mono)) = heard else {
                        continue;
                    };
                    // The second slot holds the rate the detector was made for.
                    let entry = det
                        .entry(id.clone())
                        .or_insert_with(|| (Detector::new(rate), rate as usize));
                    if entry.1 != rate as usize {
                        *entry = (Detector::new(rate), rate as usize);
                    }
                    entry.0.push(&mono);
                    if partial {
                        continue;
                    }
                    if let Some(a) = entry.0.analysis() {
                        bpm = bpm.or(entry.0.bpm());
                        analyses.insert(id.clone(), Arc::new(a));
                        *t = sound::NOW;
                    }
                    continue;
                }
                let Some((pcm, pos)) = mixer.deck_audio(id) else {
                    continue;
                };
                let (d, last) = det
                    .entry(id.clone())
                    .or_insert_with(|| (Detector::new(pcm.rate), pos));
                // Jumps (seek, new start): only the last half second counts.
                if pos < *last || pos - *last > pcm.rate as usize * 2 {
                    *last = pos.saturating_sub(pcm.rate as usize / 2);
                }
                let mono: Vec<f32> = pcm
                    .samples
                    .get(*last * 2..pos * 2)
                    .unwrap_or_default()
                    .chunks(2)
                    .map(|f| f.iter().sum::<f32>() / 2.0)
                    .collect();
                d.push(&mono);
                *last = pos;
                if partial {
                    continue;
                }
                if let Some(a) = d.analysis() {
                    bpm = bpm.or(d.bpm());
                    analyses.insert(id.clone(), Arc::new(a));
                    *t = sound::NOW;
                }
            }
        }
        if !wants_loopback {
            *lock(&self.loopback) = None;
        }
        let mut line = lock(&self.line_in);
        let wanted = cfg.sound.input.trim();
        if wanted.is_empty() || !audible.is_empty() {
            *line = None;
            det.remove(LINE_IN);
        } else if line.as_ref().is_none_or(|l| l.device != wanted) {
            *line = Some(LineIn::start(wanted));
            det.remove(LINE_IN);
        }
        let mut error = None;
        if let Some(l) = line.as_ref() {
            error = l.error();
            let rate = l.rate();
            if rate > 0 {
                let (d, _) = det
                    .entry(LINE_IN.to_string())
                    .or_insert_with(|| (Detector::new(rate), 0));
                d.push(&l.take());
                if let Some(a) = d.analysis() {
                    bpm = bpm.or(d.bpm());
                    analyses.insert(LINE_IN.to_string(), Arc::new(a));
                    audible.push((LINE_IN.to_string(), sound::NOW, 1.0));
                }
            }
        }
        // Forget detectors of songs that stopped playing.
        det.retain(|id, _| id == LINE_IN || audible.iter().any(|(a, _, _)| a == id));
        (bpm, line.is_some(), error)
    }

    /// Flashes when a newly started lyric line of the lead song contains a
    /// keyword. Returns the line being sung.
    fn lyric_cue(&self, cfg: &LightConfig, lead: Option<(&str, f64)>) -> Option<String> {
        let mut last = lock(&self.last_lead);
        let Some((id, time)) = lead else {
            *last = None;
            return None;
        };
        let prev = last.replace((id.to_string(), time));
        if !cfg.lyrics.enabled {
            return None;
        }
        let l = self.lyrics(id)?;
        if let Some((prev_id, prev_time)) = prev {
            // Only normal playback, not jumps or a new song.
            if prev_id == id && time > prev_time && time - prev_time < 1.0 {
                let hue = l
                    .started_between(prev_time, time)
                    .find_map(|line| lyrics::cue_for(&line.text, &cfg.lyrics.cues));
                if let Some(hue) = hue {
                    self.flash(hue, LYRIC_FLASH_SECS);
                }
            }
        }
        l.line_at(time)
            .map(|line| line.text.clone())
            .filter(|t| !t.is_empty())
    }

    /// Sends the looks of the Hue lamps that cannot stream (REST, slowly).
    fn hue_slow_frame(&self, want: &hue::HueSettings) {
        let slow: Vec<crate::lights::hue_lamps::HueLamp> =
            crate::lights::hue_lamps::slow_lamps(want)
                .into_iter()
                .cloned()
                .collect();
        let mut current = lock(&self.hue_slow);
        if !want.enabled || slow.is_empty() || want.bridge.trim().is_empty() {
            *current = None;
            return;
        }
        if current.as_ref().is_none_or(|(b, _)| *b != want.bridge) {
            *current = match (hue::Bridge::new(&want.bridge), crate::secrets::hue_keys()) {
                (Ok(b), Some(keys)) => crate::lights::hue_lamps::SlowLamps::start(b, keys)
                    .ok()
                    .map(|s| (want.bridge.clone(), Arc::new(s))),
                _ => None,
            };
        }
        let Some((_, lamps)) = current.as_ref() else {
            return;
        };
        // Slow lamps come after the streamed channels in the show's order.
        let looks = lock(&self.status).hue_looks.clone();
        let skip = want.channels.len();
        let frame = slow.into_iter().zip(looks.into_iter().skip(skip)).collect();
        if let Some(e) = lamps.send(frame) {
            lock(&self.status).hue_error = Some(e);
        }
    }

    /// Streams the current Hue looks; (re)opens or closes the stream in the
    /// background when the Hue settings change.
    fn hue_frame(self: &Arc<Self>) {
        let want = lock(&self.config).hue.clone();
        let open = lock(&self.hue).clone();
        let wanted = want.enabled && !want.bridge.trim().is_empty() && !want.area.is_empty();
        self.hue_slow_frame(&want);
        let same = |a: &hue::HueSettings| {
            a.bridge == want.bridge
                && a.area == want.area
                && a.channels.len() == want.channels.len()
        };
        match open {
            Some((s, stream)) if wanted && same(&s) => {
                let colours: Vec<(u8, [u16; 3])> = hue::ordered(&want.channels)
                    .iter()
                    .zip(&lock(&self.status).hue_looks)
                    .map(|(c, l)| (c.id, hue::rgb16(l)))
                    .collect();
                if let Err(e) = stream.send(colours) {
                    lock(&self.status).hue_error = Some(e.to_string());
                    *lock(&self.hue) = None;
                }
            }
            Some((s, _)) => {
                // Settings changed or Hue switched off: give the lamps back.
                *lock(&self.hue) = None;
                lock(&self.status).hue_streaming = false;
                std::thread::spawn(move || {
                    if let (Ok(b), Some(keys)) =
                        (hue::Bridge::new(&s.bridge), crate::secrets::hue_keys())
                    {
                        let _ = b.set_streaming(&keys, &s.area, false);
                    }
                });
            }
            None if wanted => {
                let mut opening = lock(&self.hue_opening);
                if opening.as_ref().is_some_and(&same) {
                    return;
                }
                *opening = Some(want.clone());
                let me = self.clone();
                std::thread::spawn(move || {
                    let result = (|| {
                        let keys = crate::secrets::hue_keys()
                            .ok_or_else(|| "pair the Hue Bridge first".to_string())?;
                        let b = hue::Bridge::new(&want.bridge).map_err(|e| e.to_string())?;
                        b.set_streaming(&keys, &want.area, true)
                            .map_err(|e| e.to_string())?;
                        let ip: std::net::IpAddr = want
                            .bridge
                            .trim()
                            .parse()
                            .map_err(|_| format!("not an IP address: {}", want.bridge))?;
                        HueStream::start((ip, 2100).into(), want.area.clone(), keys)
                            .map_err(|e| e.to_string())
                    })();
                    let failed = result.is_err();
                    {
                        let mut st = lock(&me.status);
                        st.hue_streaming = !failed;
                        st.hue_error = result.as_ref().err().cloned();
                    }
                    if let Ok(stream) = result {
                        *lock(&me.hue) = Some((want, Arc::new(stream)));
                    } else {
                        // Try again after a while.
                        std::thread::sleep(Duration::from_secs(5));
                    }
                    *lock(&me.hue_opening) = None;
                });
            }
            None => {}
        }
    }

    /// Starts the 40 Hz output loop; stops when the show is dropped.
    pub fn spawn_loop(self: &Arc<Self>, mixer: Arc<Mutex<Mixer>>) {
        let weak: Weak<Self> = Arc::downgrade(self);
        std::thread::Builder::new()
            .name("dmx-output".into())
            .spawn(move || {
                let period = Duration::from_millis(1000 / FPS);
                let mut sink: Option<Box<dyn DmxSink>> = None;
                let mut gen = u64::MAX;
                let mut next = Instant::now();
                install_panic_blackout();
                // Universes the rig used last: they get the blackout.
                let mut dark = dmx::Universes::new();
                while let Some(me) = weak.upgrade() {
                    let current_gen = *lock(&me.config_gen);
                    if current_gen != gen {
                        gen = current_gen;
                        let cfg = me.config();
                        if let Some(s) = sink.as_mut() {
                            // Switching outputs: the old one goes dark.
                            let _ = s.send(&dark);
                        }
                        sink = match dmx::open(&cfg.output) {
                            Ok(s) => {
                                lock(&me.status).output_error = None;
                                s
                            }
                            Err(e) => {
                                lock(&me.status).output_error = Some(e.to_string());
                                None
                            }
                        };
                        *lock(&SAFE_OUTPUT) = Some(cfg.output.clone());
                    }
                    if me.stop.load(Ordering::SeqCst) {
                        if let Some(s) = sink.as_mut() {
                            let _ = s.send(&dark);
                        }
                        me.stopped.store(true, Ordering::SeqCst);
                        return;
                    }
                    // Watchdog: a frame that fails (panics) sends a blackout
                    // instead of freezing the last look (lasers, strobes).
                    let frame = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        let looks = {
                            let m = lock(&mixer);
                            me.identify_looks(me.frame(&m))
                        };
                        let patch = me.config().patch;
                        let sel = lock(&me.selection).clone();
                        let mut u = show::to_dmx_with(&patch, &looks, &sel);
                        me.apply_channel_test(&patch, &mut u);
                        u
                    }));
                    me.hue_frame();
                    let universes = match frame {
                        Ok(u) => {
                            dark = blackout_like(&u);
                            *lock(&SAFE_UNIVERSES) = dark.keys().copied().collect();
                            u
                        }
                        Err(_) => {
                            tracing::error!("light frame failed: sending blackout");
                            dark.clone()
                        }
                    };
                    if let Some(s) = sink.as_mut() {
                        if let Err(e) = s.send(&universes) {
                            lock(&me.status).output_error = Some(e.to_string());
                        }
                    }
                    me.run_rdm(sink.as_mut());
                    drop(me);
                    next += period;
                    let now = Instant::now();
                    if next > now {
                        std::thread::sleep(next - now);
                    } else {
                        next = now;
                    }
                }
                // The show was dropped: leave the rig dark.
                if let Some(s) = sink.as_mut() {
                    let _ = s.send(&dark);
                }
            })
            .expect("spawn dmx loop");
    }

    /// Sends a blackout and stops the output loop (app shutdown). Waits up
    /// to half a second for the loop to send it.
    pub fn shutdown(&self) {
        self.stop.store(true, Ordering::SeqCst);
        let start = Instant::now();
        while !self.stopped.load(Ordering::SeqCst) && start.elapsed() < Duration::from_millis(500) {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// The output and universes in use, for the blackout on a panic.
static SAFE_OUTPUT: Mutex<Option<crate::lights::OutputConfig>> = Mutex::new(None);
static SAFE_UNIVERSES: Mutex<Vec<u16>> = Mutex::new(Vec::new());

/// All channels at zero in the universes of a frame: dimmers, colours, fog
/// and laser modes off.
fn blackout_like(u: &dmx::Universes) -> dmx::Universes {
    u.keys().map(|k| (*k, [0u8; 512])).collect()
}

/// On a panic anywhere in the app, a fresh output sends a blackout so the
/// last frame (lasers, strobe, fog) does not stay on.
fn install_panic_blackout() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            previous(info);
            // Panics inside a frame are caught by the loop's watchdog.
            if std::thread::current().name() == Some("dmx-output") {
                return;
            }
            let Some(cfg) = SAFE_OUTPUT.try_lock().ok().and_then(|o| o.clone()) else {
                return;
            };
            let universes: dmx::Universes = SAFE_UNIVERSES
                .try_lock()
                .map(|u| u.iter().map(|k| (*k, [0u8; 512])).collect())
                .unwrap_or_default();
            if let Ok(Some(mut sink)) = dmx::open(&cfg) {
                let _ = sink.send(&universes);
            }
        }));
    });
}

/// Names of the ranges a selection shows.
pub fn active_figures(
    patch: &[crate::lights::PatchedFixture],
    sel: &Selection,
) -> Vec<ActiveFigure> {
    sel.ranges
        .iter()
        .filter_map(|((fi, ci), ri)| {
            let f = patch.get(*fi)?;
            let c = f.profile.channels.get(*ci)?;
            Some(ActiveFigure {
                index: *fi,
                fixture: f.name.clone(),
                channel: if c.description.is_empty() {
                    format!("{} {}", ci + 1, format!("{:?}", c.function).to_lowercase())
                } else {
                    c.description.clone()
                },
                figure: crate::songdb::range_label(*ri, &c.ranges.get(*ri)?.name),
            })
        })
        .collect()
}

pub fn seed(id: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::{builtin_profiles, PatchedFixture};

    #[test]
    fn channel_test_sends_the_value_to_one_channel() {
        let par = PatchedFixture {
            name: "par".into(),
            profile: builtin_profiles()[2].clone(),
            universe: 1,
            address: 10,
            ..Default::default()
        };
        let show = LightShow::new(
            LightConfig {
                patch: vec![par.clone()],
                ..Default::default()
            },
            None,
        );
        let patch = vec![par];
        let mut u = dmx::Universes::new();
        show.test_channel(Some((0, 2, 77)), Duration::from_secs(5));
        assert_eq!(show.identifying(), Some(0));
        show.apply_channel_test(&patch, &mut u);
        assert_eq!(u[&1][11], 77);
        // Out of range and ended: nothing changes.
        let mut u = dmx::Universes::new();
        show.test_channel(Some((0, 9, 77)), Duration::from_secs(5));
        show.apply_channel_test(&patch, &mut u);
        assert!(u.is_empty());
        show.test_channel(None, Duration::ZERO);
        show.apply_channel_test(&patch, &mut u);
        assert!(u.is_empty() && show.identifying().is_none());
    }

    #[test]
    fn hue_lamps_take_the_picked_preset() {
        use crate::lights::hue::{HueChannel, HueSettings};
        let mut cfg = LightConfig {
            hue: HueSettings {
                enabled: true,
                channels: vec![HueChannel {
                    id: 0,
                    name: "Hue 0".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        };
        // Default presets: Blackout, White.
        cfg.show.active_preset = Some(1);
        let show = LightShow::new(cfg, None);
        show.frame(&Mixer::new(44_100));
        let st = show.status();
        assert_eq!(st.preset.as_deref(), Some("White"));
        let hue = st.hue_looks[0];
        assert!(hue.dimmer > 0.5 && hue.r > 0.9 && hue.g > 0.9 && hue.b > 0.9);
    }

    #[test]
    fn ambience_lamps_crossfade_while_spots_follow_at_once() {
        let par = |feel| PatchedFixture {
            name: "Par".into(),
            profile: builtin_profiles()[1].clone(),
            address: 1,
            feel,
            ..Default::default()
        };
        let mut cfg = LightConfig {
            patch: vec![par(None), par(Some(1.0))],
            ..Default::default()
        };
        // Preset "Blackout", then "White".
        cfg.show.active_preset = Some(0);
        let show = LightShow::new(cfg.clone(), None);
        let mixer = Mixer::new(44_100);
        show.frame(&mixer);
        cfg.show.active_preset = Some(1);
        show.set_config(cfg);
        std::thread::sleep(Duration::from_millis(50));
        let l = show.frame(&mixer);
        assert!(l[0].dimmer > 0.99, "the spot jumps: {l:?}");
        assert!(l[1].dimmer < 0.1, "the wash fades in slowly: {l:?}");
    }

    #[test]
    fn brightness_limits_hold_for_presets_too() {
        use crate::lights::hue::{HueChannel, HueSettings};
        use crate::lights::hue_lamps::HueLamp;
        let mut cfg = LightConfig {
            patch: vec![PatchedFixture {
                name: "Par".into(),
                profile: builtin_profiles()[1].clone(),
                address: 1,
                max_level: Some(0.4),
                ..Default::default()
            }],
            hue: HueSettings {
                enabled: true,
                channels: vec![HueChannel {
                    id: 0,
                    name: "Sofa".into(),
                    lamp: "l1".into(),
                    ..Default::default()
                }],
                lamps: vec![
                    HueLamp {
                        id: "l1".into(),
                        entertainment: "e1".into(),
                        max_level: Some(0.5),
                        ..Default::default()
                    },
                    HueLamp {
                        id: "l2".into(),
                        name: "Hall".into(),
                        max_level: Some(0.2),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
            ..Default::default()
        };
        // Preset "White" at full brightness.
        cfg.show.active_preset = Some(1);
        let show = LightShow::new(cfg, None);
        let looks = show.frame(&Mixer::new(44_100));
        assert!(looks[0].dimmer <= 0.4 + 1e-4 && looks[0].dimmer > 0.3);
        let st = show.status();
        assert_eq!(
            st.hue_looks.len(),
            2,
            "streamed lamp and the slow hall light"
        );
        assert!(st.hue_looks[0].dimmer <= 0.5 + 1e-4 && st.hue_looks[0].dimmer > 0.4);
        assert!(st.hue_looks[1].dimmer <= 0.2 + 1e-4);
        assert_eq!(st.hue_lamps[1].name, "Hall");
        assert!(!st.hue_lamps[1].fast);
    }

    #[test]
    fn hue_lamps_play_with_their_group() {
        use crate::lights::hue::{HueChannel, HueSettings};
        let par = PatchedFixture {
            name: "Par".into(),
            profile: builtin_profiles()[1].clone(),
            group: "Room".into(),
            address: 1,
            ..Default::default()
        };
        let ch = |id, x: f32, group: &str| HueChannel {
            id,
            name: format!("Hue {id}"),
            x,
            group: group.into(),
            ..Default::default()
        };
        let cfg = LightConfig {
            patch: vec![par],
            groups: vec![crate::lights::FixtureGroup {
                name: "Room".into(),
                ..Default::default()
            }],
            hue: HueSettings {
                enabled: true,
                channels: vec![ch(0, 0.5, "Room"), ch(1, -0.5, "")],
                ..Default::default()
            },
            ..Default::default()
        };
        let show = LightShow::new(cfg, None);
        let looks = show.frame(&Mixer::new(44_100));
        let st = show.status();
        assert_eq!(looks.len(), 1);
        assert_eq!(st.hue_looks.len(), 2);
        // Ordered left to right: channel 1 first; channel 0 shares the par's group.
        let (par, room) = (looks[0], st.hue_looks[1]);
        assert_eq!((par.r, par.g, par.b), (room.r, room.g, room.b));
        assert!(!st.hue_streaming);
    }

    #[test]
    fn unanalysed_songs_follow_live_beats() {
        let cfg = LightConfig {
            patch: vec![PatchedFixture {
                name: "par".into(),
                profile: builtin_profiles()[1].clone(),
                universe: 0,
                address: 1,
                ..Default::default()
            }],
            ..Default::default()
        };
        let show = LightShow::new(cfg.clone(), None);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.wav");
        crate::testutil::write_wav(&path, 44_100, 12.0, 120.0);
        let pcm = Arc::new(crate::decode::decode_file(&path, 44_100).unwrap());
        // Not given to the show: no analysis, like a song still being analysed.
        let mut mixer = Mixer::new(44_100);
        mixer.play_now("new-song".into(), pcm);
        let mut buf = vec![0.0; 2 * 1_102];
        for _ in 0..360 {
            mixer.render(&mut buf);
            show.frame(&mixer);
        }
        let st = show.status();
        assert!(st.listening && !st.line_in);
        assert!(
            (st.live_bpm.unwrap() - 120.0).abs() <= 2.0,
            "{:?}",
            st.live_bpm
        );
        assert_eq!(st.bpm, st.live_bpm);
        assert!(show.frame(&mixer)[0].dimmer > 0.0);
        // Switched off: no live tempo, the song waits for its analysis.
        let mut off = cfg;
        off.sound.fallback = false;
        show.set_config(off);
        show.frame(&mixer);
        assert!(!show.status().listening && show.status().bpm.is_none());
    }

    #[test]
    fn songs_being_analysed_follow_their_partial_analysis() {
        let cfg = LightConfig {
            patch: vec![PatchedFixture {
                name: "par".into(),
                profile: builtin_profiles()[1].clone(),
                universe: 0,
                address: 1,
                ..Default::default()
            }],
            ..Default::default()
        };
        let show = LightShow::new(cfg, None);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.wav");
        crate::testutil::write_wav(&path, 44_100, 12.0, 120.0);
        let pcm = Arc::new(crate::decode::decode_file(&path, 44_100).unwrap());
        // The first 8 s are analysed (at a tempo the detector would not hear).
        let beats: Vec<f64> = (0..20).map(|i| i as f64 * 0.6).collect();
        let partial = Analysis {
            bpm: 100.0,
            beats,
            duration: 8.0,
            ..Default::default()
        };
        show.offer_partial("new-song", partial, (0.0, 8.0));
        let mut mixer = Mixer::new(44_100);
        mixer.play_now("new-song".into(), pcm);
        let mut buf = vec![0.0; 2 * 1_102];
        // 3 s in: inside the analysed part.
        for _ in 0..120 {
            mixer.render(&mut buf);
            show.frame(&mixer);
        }
        let st = show.status();
        assert!((st.bpm.unwrap() - 100.0).abs() < 0.5, "{:?}", st.bpm);
        assert!(st.live_bpm.is_none());
        // 7 s in: too close to the end of it, the live detector takes over.
        for _ in 0..160 {
            mixer.render(&mut buf);
            show.frame(&mixer);
        }
        let st = show.status();
        assert!((st.bpm.unwrap() - 120.0).abs() <= 2.0, "{:?}", st.bpm);
        // The full analysis replaces the partial one.
        show.store_analysis(
            &crate::library::Track {
                id: "new-song".into(),
                path: path.clone(),
                title: "New".into(),
                artist: None,
                album: None,
                genre: None,
                year: None,
                duration_secs: 12.0,
            },
            Analysis::default(),
            true,
        );
        assert!(show.partial("new-song").is_none());
    }

    #[test]
    fn youtube_songs_follow_beats_tapped_in_their_window() {
        let cfg = LightConfig {
            patch: vec![PatchedFixture {
                name: "par".into(),
                profile: builtin_profiles()[1].clone(),
                universe: 0,
                address: 1,
                ..Default::default()
            }],
            ..Default::default()
        };
        let show = LightShow::new(cfg, None);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.wav");
        crate::testutil::write_wav(&path, 44_100, 12.0, 120.0);
        let clicks = crate::decode::decode_file(&path, 44_100).unwrap();
        let mono: Vec<f32> = clicks.samples.chunks(2).map(|f| f[0]).collect();
        let yt = crate::youtube::track("ddddddddddd", None, None, 12.0);
        // The deck itself is silence: the sound only reaches the show
        // through the tap.
        let mut mixer = Mixer::new(44_100);
        mixer.play_now(
            yt.id.clone(),
            Arc::new(crate::youtube::silence(&yt, 44_100)),
        );
        let mut buf = vec![0.0; 2 * 1_102];
        for _ in 0..40 {
            mixer.render(&mut buf);
            show.frame(&mixer);
        }
        assert!(!show.status().listening);
        for block in mono.chunks(1_102).take(440) {
            crate::youtube::push_live(&yt.id, 44_100, block.to_vec());
            mixer.render(&mut buf);
            show.frame(&mixer);
        }
        let st = show.status();
        assert!(st.listening && !st.line_in);
        assert!(
            (st.live_bpm.unwrap() - 120.0).abs() <= 2.0,
            "{:?}",
            st.live_bpm
        );
        assert!(!show.loopback_active());
    }

    #[test]
    fn dj_target_and_focus_aim_the_heads() {
        let mut head = PatchedFixture {
            name: "Head".into(),
            profile: builtin_profiles()
                .into_iter()
                .find(|p| p.name.starts_with("Moving head"))
                .unwrap(),
            address: 1,
            ..Default::default()
        };
        crate::lights::targets::calibrate(&mut head, "Couple", 0.2, 0.3);
        let mut cfg = LightConfig {
            patch: vec![head.clone(), head],
            ..Default::default()
        };
        cfg.show.target = "Couple".into();
        let show = LightShow::new(cfg, None);
        let mixer = Mixer::new(44_100);
        let l = show.frame(&mixer);
        assert!((l[0].pan - 0.2).abs() < 0.05 && l[0].tilt == 0.3, "{l:?}");
        show.set_focus(Some(crate::lights::targets::Focus {
            fixture: 1,
            pan: 0.9,
            tilt: 0.1,
        }));
        let l = show.frame(&mixer);
        assert_eq!((l[1].pan, l[1].tilt, l[1].dimmer), (0.9, 0.1, 1.0));
    }

    #[test]
    fn live_blinder_lights_every_fixture() {
        let par = PatchedFixture {
            name: "Par".into(),
            profile: builtin_profiles()[1].clone(),
            address: 1,
            ..Default::default()
        };
        let show = LightShow::new(
            LightConfig {
                patch: vec![par.clone(), par],
                ..Default::default()
            },
            None,
        );
        let mixer = Mixer::new(44_100);
        show.live(crate::lights::live::LiveFx::Blinder);
        let l = show.frame(&mixer);
        assert!(l.iter().all(|l| l.dimmer > 0.9 && l.w > 0.9), "{l:?}");
        assert_eq!(show.status().live, vec!["blinder"]);
    }

    #[test]
    fn shutdown_stops_the_loop_after_a_blackout() {
        let show = LightShow::new(LightConfig::default(), None);
        show.spawn_loop(Arc::new(Mutex::new(Mixer::new(44_100))));
        show.shutdown();
        assert!(show.stopped.load(Ordering::SeqCst));
        let mut u = dmx::Universes::new();
        u.insert(3, [255u8; 512]);
        assert_eq!(blackout_like(&u)[&3], [0u8; 512]);
    }

    #[test]
    fn zones_and_flash_limit_apply_to_live_frames() {
        use crate::lights::safety::Zone;
        let head = PatchedFixture {
            name: "Head".into(),
            profile: builtin_profiles()
                .into_iter()
                .find(|p| p.name.starts_with("Moving head"))
                .unwrap(),
            address: 1,
            zone: Some(Zone {
                tilt_min: 0.9,
                ..Default::default()
            }),
            ..Default::default()
        };
        let show = LightShow::new(
            LightConfig {
                patch: vec![head],
                ..Default::default()
            },
            None,
        );
        let mixer = Mixer::new(44_100);
        for _ in 0..3 {
            let l = show.frame(&mixer)[0];
            assert!(l.tilt >= 0.9 && l.strobe == 0.0, "{l:?}");
        }
    }

    #[test]
    fn shown_event_image_colours_the_lights() {
        let show = LightShow::new(
            LightConfig {
                patch: vec![PatchedFixture {
                    name: "par".into(),
                    profile: builtin_profiles()[1].clone(),
                    universe: 0,
                    address: 1,
                    ..Default::default()
                }],
                ..Default::default()
            },
            None,
        );
        // Many red top-priority images: an image is (deterministically) picked.
        let red: Vec<EventImage> = (0..20)
            .map(|i| EventImage {
                id: format!("red{i}"),
                name: "red.png".into(),
                mime: "image/png".into(),
                width: 1,
                height: 1,
                tags: vec![],
                priority: 5,
                colors: vec![[255, 0, 0]],
            })
            .collect();
        show.set_images(red, ImageSettings::default());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.wav");
        crate::testutil::write_wav(&path, 44_100, 8.0, 120.0);
        let pcm = Arc::new(crate::decode::decode_file(&path, 44_100).unwrap());
        let mut track = crate::library::read_track(&path);
        // The image draw is seeded by the track id; the id from the random
        // temp path made the "no image" outcome possible (about 2 %), so use a
        // fixed id that draws an image in every section (checked for sections
        // 0..8 with the std SipHash `DefaultHasher`).
        track.id = "image-colours-test-0".into();
        show.track_loaded(&track, pcm.clone());
        let start = Instant::now();
        while show.analysis(&track.id).is_none() {
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut mixer = Mixer::new(44_100);
        mixer.play_now(track.id.clone(), pcm);
        let mut buf = vec![0.0; 2 * 44_100 * 2];
        mixer.render(&mut buf);
        let l = show.frame(&mixer)[0];
        assert!(show.status().image.is_some());
        assert!(l.r > 0.9 && l.g < 0.4 && l.b < 0.4, "{l:?}");
    }

    #[test]
    fn music_pause_holds_the_look_or_uses_the_pause_preset() {
        let show = LightShow::new(
            LightConfig {
                patch: vec![PatchedFixture {
                    name: "par".into(),
                    profile: builtin_profiles()[1].clone(),
                    universe: 0,
                    address: 1,
                    ..Default::default()
                }],
                ..Default::default()
            },
            None,
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.wav");
        crate::testutil::write_wav(&path, 44_100, 8.0, 120.0);
        let pcm = Arc::new(crate::decode::decode_file(&path, 44_100).unwrap());
        let mut mixer = Mixer::new(44_100);
        mixer.play_now("t".into(), pcm);
        let mut buf = vec![0.0; 2 * 44_100];
        mixer.render(&mut buf);
        let playing = show.frame(&mixer);
        assert!(playing[0].dimmer > 0.0);
        mixer.paused = true;
        mixer.render(&mut buf);
        assert_eq!(show.frame(&mixer), playing);
        assert!(show.status().held);

        let mut cfg = show.config();
        cfg.show.presets[1].pause = true;
        show.set_config(cfg.clone());
        let white = show.frame(&mixer);
        assert_eq!((white[0].r, white[0].w, white[0].dimmer), (1.0, 1.0, 1.0));
        assert_eq!(show.status().preset.as_deref(), Some("White"));

        // A picked preset wins also while the music plays.
        cfg.show.active_preset = Some(0);
        show.set_config(cfg);
        mixer.paused = false;
        assert_eq!(show.frame(&mixer)[0].dimmer, 0.0);
        assert_eq!(show.status().preset.as_deref(), Some("Blackout"));
    }

    #[test]
    fn analyses_loaded_tracks_and_drives_looks() {
        let show = LightShow::new(
            LightConfig {
                patch: vec![PatchedFixture {
                    name: "par".into(),
                    profile: builtin_profiles()[1].clone(),
                    universe: 0,
                    address: 1,
                    ..Default::default()
                }],
                ..Default::default()
            },
            None,
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.wav");
        crate::testutil::write_wav(&path, 44_100, 8.0, 120.0);
        let pcm = Arc::new(crate::decode::decode_file(&path, 44_100).unwrap());
        let track = crate::library::read_track(&path);
        show.track_loaded(&track, pcm.clone());
        let start = Instant::now();
        while show.analysis(&track.id).is_none() {
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut mixer = Mixer::new(44_100);
        mixer.play_now(track.id.clone(), pcm);
        let mut buf = vec![0.0; 2 * 44_100 * 2];
        mixer.render(&mut buf);
        let looks = show.frame(&mixer);
        assert_eq!(looks.len(), 1);
        assert!(looks[0].dimmer > 0.0);
        let st = show.status();
        assert!((st.bpm.unwrap() - 120.0).abs() < 2.0, "{:?}", st.bpm);
        assert_eq!(st.ai_plan, AiPlanState::Auto);

        // Add a laser and an AI plan that shows the tunnel in every section.
        let mut cfg = show.config();
        cfg.patch.push(PatchedFixture {
            name: "Laser".into(),
            profile: builtin_profiles().pop().unwrap(),
            address: 10,
            ..Default::default()
        });
        show.set_config(cfg.clone());
        use crate::analysis::SectionKind::*;
        use crate::lights::figures::{Cue, SectionPlan};
        let plan = LightPlan {
            sections: [Intro, Verse, Chorus, Break, Outro]
                .into_iter()
                .map(|kind| SectionPlan {
                    look: String::new(),
                    target: String::new(),
                    kind,
                    cues: vec![Cue {
                        fixture: 1,
                        channel: 1,
                        ranges: vec![1],
                    }],
                    change_every_bars: 4,
                    dark: vec![],
                    idea: "Tunnel all night".into(),
                })
                .collect(),
        };
        show.set_plan(&track.id, lightplan::rig_hash(&cfg.patch), plan);
        show.frame(&mixer);
        let st = show.status();
        assert_eq!(st.ai_plan, AiPlanState::Planned);
        assert_eq!(st.idea.as_deref(), Some("Tunnel all night"));
        assert_eq!(st.figures.len(), 1);
        assert_eq!(st.figures[0].figure, "Tunnel");
        assert_eq!(st.figures[0].channel, "Figure");
        assert!((16..=31)
            .contains(&show::to_dmx_with(&cfg.patch, &st.looks, &lock(&show.selection))[&0][10]));
    }

    #[test]
    fn lyric_keyword_flashes_once_when_the_line_starts() {
        let show = LightShow::new(LightConfig::default(), None);
        show.set_lyrics(
            "t",
            crate::lyrics::parse_lrc("[00:01.00]Calm words\n[00:02.00]Set the night on fire\n"),
        );
        let cfg = show.config();
        let flashed = || lock(&show.flash).map(|(f, _)| f.hue);
        assert_eq!(show.lyric_cue(&cfg, Some(("t", 0.5))), None);
        assert_eq!(
            show.lyric_cue(&cfg, Some(("t", 1.2))).as_deref(),
            Some("Calm words")
        );
        assert_eq!(flashed(), None);
        let line = show.lyric_cue(&cfg, Some(("t", 2.05)));
        assert_eq!(line.as_deref(), Some("Set the night on fire"));
        // "night" comes before "fire" in the line.
        assert_eq!(flashed(), Some(0.72));
        // A jump (seek) does not trigger old lines.
        *lock(&show.flash) = None;
        show.lyric_cue(&cfg, Some(("t", 0.1)));
        show.lyric_cue(&cfg, Some(("t", 5.0)));
        assert_eq!(flashed(), None);
        // Switched off: no lines, no flashes.
        let mut off = cfg.clone();
        off.lyrics.enabled = false;
        assert_eq!(show.lyric_cue(&off, Some(("t", 5.1))), None);
    }

    #[test]
    fn a_hard_cut_flashes_the_lights() {
        let show = LightShow::new(LightConfig::default(), None);
        let pcm = |l: f32| {
            Arc::new(crate::decode::Pcm {
                rate: 1000,
                samples: vec![l; 20_000],
            })
        };
        let mut mixer = Mixer::new(1000);
        mixer.play_now("a".into(), pcm(1.0));
        show.frame(&mixer);
        assert!(lock(&show.flash).is_none());
        mixer.crossfade_at(
            "b".into(),
            pcm(1.0),
            0.03,
            0.0,
            0.0,
            1.0,
            crate::mixer::TransitionStyle::Cut,
            0.5,
        );
        let mut out = vec![0.0; 2 * 10];
        mixer.render(&mut out);
        show.frame(&mixer);
        assert!(lock(&show.flash).is_some());
    }

    #[test]
    fn calm_crowd_dims_the_lights() {
        let cfg = LightConfig {
            patch: vec![PatchedFixture {
                name: "par".into(),
                profile: builtin_profiles()[1].clone(),
                universe: 0,
                address: 1,
                ..Default::default()
            }],
            ..Default::default()
        };
        let show = LightShow::new(cfg, None);
        show.flash(0.0, 5.0);
        let mixer = Mixer::new(44_100);
        let full = show.frame(&mixer)[0].dimmer;
        show.set_crowd(Some(0.0));
        let calm = show.frame(&mixer)[0].dimmer;
        assert!(full > 0.5);
        assert!((calm - full * 0.7).abs() < 0.05, "{calm} vs {full}");
    }

    #[test]
    fn lyrics_file_next_to_the_song_wins_also_offline() {
        let dir = tempfile::tempdir().unwrap();
        let song = dir.path().join("Song.wav");
        std::fs::write(&song, b"").unwrap();
        std::fs::write(dir.path().join("Song.lrc"), "[00:01.00]Own words\n").unwrap();
        let mut cfg = LightConfig::default();
        cfg.lyrics.enabled = false;
        let show = LightShow::new(cfg, None);
        let track = Track {
            id: "s".into(),
            path: song,
            title: "Song".into(),
            artist: Some("Band".into()),
            album: None,
            genre: None,
            year: None,
            duration_secs: 10.0,
        };
        show.load_lyrics(&track);
        let l = show.lyrics("s").expect("lyrics from the file");
        assert_eq!(l.lines[0].text, "Own words");
    }

    #[test]
    fn better_palette_sources_win_and_settings_apply() {
        use crate::palette::{Palette, PaletteSource};
        let pal = |source| Palette {
            colors: vec![[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            source,
        };
        let mut cfg = LightConfig::default();
        cfg.palette.from_lyrics = true;
        let show = LightShow::new(cfg.clone(), None);
        assert_eq!(show.palette("t").source, PaletteSource::Lights);
        assert!(show.offer_palette("t", pal(PaletteSource::Video)));
        // Lyrics do not replace a video palette.
        assert!(!show.offer_palette("t", pal(PaletteSource::Lyrics)));
        assert_eq!(show.palette("t").source, PaletteSource::Video);
        // Switched off: back to the light show's own colours.
        cfg.palette.from_video = false;
        show.set_config(cfg);
        assert_eq!(show.palette("t").source, PaletteSource::Lights);
        assert!(!show.offer_palette("u", pal(PaletteSource::Video)));
    }

    struct SimSink(crate::lights::rdm::SimulatedLine);

    impl DmxSink for SimSink {
        fn send(&mut self, _: &dmx::Universes) -> std::io::Result<()> {
            Ok(())
        }
        fn rdm(&mut self) -> Option<&mut dyn crate::lights::rdm::RdmPort> {
            Some(&mut self.0)
        }
    }

    #[test]
    fn rdm_jobs_run_on_the_output() {
        use crate::lights::rdm::{demo_devices, Job, SimulatedLine};
        let show = LightShow::new(LightConfig::default(), None);
        show.rdm_queue(Job::Scan);
        assert!(show.rdm_status().busy);
        let mut sink: Box<dyn DmxSink> = Box::new(SimSink(SimulatedLine::new(demo_devices())));
        show.run_rdm(Some(&mut sink));
        let st = show.rdm_status();
        assert!(!st.busy && st.scanned && !st.unsupported);
        assert_eq!(st.devices.len(), demo_devices().len());
        assert_eq!(st.proposals.len(), demo_devices().len());
        // Outputs without RDM say so.
        show.rdm_queue(Job::Scan);
        show.run_rdm(None);
        assert!(show.rdm_status().unsupported);
    }
}
