//! Manual deck controls (#240): tempo, gain trim, sync, headphone cue per
//! deck and an early start of the next song on the idle deck. The mixer
//! holds the per-song tempo and trim; this module checks the DJ's input,
//! keeps synced decks locked and the headphones in time with a deck.

use std::collections::HashSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::analysis::Analysis;
use crate::cue::CueError;
use crate::engine::{lock, Engine};
use crate::mixer::{DeckControl, RunningDeck};
use crate::strip::StripParams;

/// Deck settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DeckSettings {
    /// Largest tempo change of the tempo control, in percent (±).
    pub tempo_range_pct: f64,
    /// The DJ's main volume in dB (#242).
    pub main_db: f32,
    /// EQ with a mid knob (three bands) instead of high and low (#242).
    pub three_band: bool,
    /// The filter knob of deck A / B is the stem filter (#295).
    pub stem_filter: [bool; 2],
}

/// Main volume range in dB.
pub const MAIN_MIN_DB: f32 = -40.0;
pub const MAIN_MAX_DB: f32 = 0.0;

/// The mixer as the desktop shows it (#242), polled several times a second.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MixerStatus {
    pub main_db: f32,
    pub phones_db: f64,
    /// The master plays on the headphones (MASTER button).
    pub master_cue: bool,
    pub three_band: bool,
    /// Filter knob of deck A / B is the stem filter (#295).
    pub stem_filter: [bool; 2],
    /// Output level, left and right (1.0 = full scale).
    pub main_level: [f32; 2],
    /// Level of each running deck before its channel fader.
    pub decks: Vec<DeckLevel>,
    /// The crossfader (#261): the song it comes from and how far it is
    /// towards the other side (0..1).
    pub crossfade_from: Option<String>,
    pub crossfade: f32,
    /// A silent deck whose song the automix will replace with the next
    /// one soon (#261): its waveform blinks gently.
    pub load_soon: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckLevel {
    pub track_id: String,
    pub level: f32,
}

pub const DEFAULT_TEMPO_RANGE_PCT: f64 = 8.0;
pub const MIN_TEMPO_RANGE_PCT: f64 = 2.0;
pub const MAX_TEMPO_RANGE_PCT: f64 = 50.0;
/// Gain trim range in dB (±).
pub const TRIM_RANGE_DB: f32 = 12.0;

impl Default for DeckSettings {
    fn default() -> Self {
        Self {
            tempo_range_pct: DEFAULT_TEMPO_RANGE_PCT,
            main_db: 0.0,
            three_band: false,
            stem_filter: [false; 2],
        }
    }
}

impl DeckSettings {
    pub fn clamped(mut self) -> Self {
        self.tempo_range_pct = if self.tempo_range_pct.is_finite() {
            self.tempo_range_pct
                .clamp(MIN_TEMPO_RANGE_PCT, MAX_TEMPO_RANGE_PCT)
        } else {
            DEFAULT_TEMPO_RANGE_PCT
        };
        self.main_db = if self.main_db.is_finite() {
            self.main_db.clamp(MAIN_MIN_DB, MAIN_MAX_DB)
        } else {
            0.0
        };
        self
    }
}

/// Sync locks and the deck the headphones follow.
#[derive(Debug, Default)]
pub struct DjState {
    /// Songs whose deck follows the other deck's tempo and beats.
    synced: HashSet<String>,
    /// Song whose deck the headphones play in time.
    cue: Option<String>,
    /// Songs on the fixed decks A and B as the screen and the controller
    /// show them (#245).
    lanes: [Option<String>; 2],
}

/// Puts the songs to show (`now` = playing or outgoing, `next` = incoming
/// or next) onto the fixed decks A and B: a song already on a deck keeps
/// it, a new one takes the free deck, the playing song starts on A.
pub fn assign_lanes(
    prev: &[Option<String>; 2],
    now: Option<&str>,
    next: Option<&str>,
) -> [Option<String>; 2] {
    let want: Vec<&str> = [now, next].into_iter().flatten().collect();
    let mut lanes = prev.clone();
    for l in &mut lanes {
        if l.as_deref().is_some_and(|id| !want.contains(&id)) {
            *l = None;
        }
    }
    for id in want {
        if lanes.iter().any(|l| l.as_deref() == Some(id)) {
            continue;
        }
        if let Some(free) = lanes.iter_mut().find(|l| l.is_none()) {
            *free = Some(id.to_string());
        }
    }
    lanes
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum DeckError {
    #[error("YouTube songs can't change tempo, sync or play on the headphones.")]
    YouTube,
    #[error("Sync needs a second deck that plays.")]
    NoPartner,
    #[error("Sync needs the beats of both songs; wait for the analysis.")]
    NoBeats,
    #[error("The tempos are too far apart for the tempo range.")]
    TooFar,
    #[error("Song not found.")]
    UnknownTrack,
    #[error("Start the playlist first.")]
    NothingPlays,
    #[error("Start the other deck first, then mix it in with the crossfader.")]
    NotRunning,
    #[error("The deck on the speakers can't jump back to its cue point.")]
    OnAir,
    #[error("This hot cue is not there yet; wait for the analysis.")]
    NoHotCue,
    #[error("YouTube songs can't jump to a hot cue.")]
    YouTubeJump,
    #[error("Wait until the crossfade has ended.")]
    Fading,
    #[error("There is no next song in the playlist.")]
    NoNext,
    #[error("The stems of this song are not ready yet.")]
    NoStems,
    #[error("YouTube songs have no stems.")]
    YouTubeStems,
    #[error(transparent)]
    Cue(#[from] CueError),
}

impl DeckError {
    /// Short code the desktop UI translates.
    pub fn code(&self) -> &'static str {
        match self {
            Self::YouTube => "youtube",
            Self::NoPartner => "noPartner",
            Self::NoBeats => "noBeats",
            Self::TooFar => "tooFar",
            Self::UnknownTrack => "unknownTrack",
            Self::NothingPlays => "nothingPlays",
            Self::NotRunning => "notRunning",
            Self::OnAir => "onAir",
            Self::NoHotCue => "noHotCue",
            Self::YouTubeJump => "youtubeJump",
            Self::Fading => "fading",
            Self::NoNext => "noNext",
            Self::NoStems => "noStems",
            Self::YouTubeStems => "youtubeStems",
            Self::Cue(CueError::NoDevice) => "noDevice",
            Self::Cue(_) => "cue",
        }
    }
}

/// The waveform of a silent deck blinks this long before the automix
/// replaces its song (#261).
const LOAD_SOON_SECS: f64 = 20.0;

/// Phase error below which a synced deck is left alone (seconds).
const PHASE_OK_SECS: f64 = 0.004;
/// An early started deck further off than this jumps into phase.
const PHASE_JUMP_SECS: f64 = 0.03;
/// Largest tempo bend that pulls a deck into phase: small on the master
/// so the pitch wobble is not heard, larger on a silent deck.
const BEND_ON_AIR: f64 = 0.01;
const BEND_SILENT: f64 = 0.03;
/// Time a phase error is corrected in.
const BEND_SECS: f64 = 0.5;

fn is_youtube(track_id: &str) -> bool {
    crate::youtube::video_of_track(track_id).is_some()
}

/// Tempo factor that makes `bpm` run at `target` BPM, also at half or
/// double time when that needs less change.
pub fn sync_ratio(bpm: f64, target: f64) -> Option<f64> {
    if bpm <= 0.0 || target <= 0.0 {
        return None;
    }
    let r = target / bpm;
    [r, r * 2.0, r / 2.0]
        .into_iter()
        .min_by(|a, b| a.ln().abs().total_cmp(&b.ln().abs()))
}

/// Seconds (of the song on deck `me`) to move it so its beats fall on the
/// beats of `other`: positive = move ahead. Within half a beat.
pub fn phase_offset(me: &Analysis, me_pos: f64, other: &Analysis, other_pos: f64) -> Option<f64> {
    let (_, pm) = me.beat_at(me_pos)?;
    let (_, po) = other.beat_at(other_pos)?;
    let mut d = po - pm;
    if d > 0.5 {
        d -= 1.0;
    } else if d <= -0.5 {
        d += 1.0;
    }
    Some(d * 60.0 / me.tempo_at(me_pos).max(1.0))
}

/// Seconds (of the song on deck `me`) to move it so its bars fall on the
/// bars of `other`: downbeat on downbeat (#303). Within half a bar; `None`
/// when a song has no downbeats or the bars have different lengths.
pub fn bar_offset(me: &Analysis, me_pos: f64, other: &Analysis, other_pos: f64) -> Option<f64> {
    let (pm, len) = me.bar_beat_at(me_pos)?;
    let (po, other_len) = other.bar_beat_at(other_pos)?;
    if len != other_len {
        return None;
    }
    let len = len as f64;
    let mut d = (po - pm).rem_euclid(len);
    if d > len / 2.0 {
        d -= len;
    }
    Some(d * 60.0 / me.tempo_at(me_pos).max(1.0))
}

impl Engine {
    pub fn deck_settings(&self) -> DeckSettings {
        self.settings().decks
    }

    pub fn set_deck_settings(&self, s: DeckSettings) {
        let s = s.clamped();
        self.update_settings(|x| x.decks = s.clone());
        {
            let mut mix = lock(self.player.mixer());
            mix.main_target = crate::loudness::db_to_gain(s.main_db as f64);
            if mix.three_band() != s.three_band {
                mix.set_three_band(s.three_band);
            }
        }
        // Tempos beyond a smaller range come back into it.
        let max = s.tempo_range_pct / 100.0;
        let mut mix = lock(self.player.mixer());
        for d in mix.running() {
            let mut c = mix.controls(&d.track_id);
            if (c.tempo - 1.0).abs() > max {
                c.tempo = 1.0 + (c.tempo - 1.0).clamp(-max, max);
                mix.set_controls(&d.track_id, c);
            }
        }
    }

    /// Beats of a song: its analysis, or the part analysed so far.
    fn deck_beats(&self, track_id: &str) -> Option<Arc<Analysis>> {
        self.lights
            .analysis(track_id)
            .or_else(|| self.lights.partial(track_id).map(|p| p.0))
            .filter(|a| a.beats.len() >= 2)
    }

    /// Sets a deck's tempo in percent (within the tempo range); ends its sync.
    pub fn deck_tempo(&self, track_id: &str, pct: f64) -> Result<(), DeckError> {
        if is_youtube(track_id) {
            return Err(DeckError::YouTube);
        }
        let range = self.deck_settings().tempo_range_pct;
        let pct = if pct.is_finite() { pct } else { 0.0 };
        lock(&self.dj).synced.remove(track_id);
        let mut mix = lock(self.player.mixer());
        let mut c = mix.controls(track_id);
        c.tempo = 1.0 + pct.clamp(-range, range) / 100.0;
        mix.set_controls(track_id, c);
        mix.set_bend(track_id, 0.0);
        Ok(())
    }

    /// Sets a deck's gain trim in dB (±12).
    pub fn deck_trim(&self, track_id: &str, db: f32) {
        let db = if db.is_finite() { db } else { 0.0 };
        let mut mix = lock(self.player.mixer());
        let mut c = mix.controls(track_id);
        c.trim_db = db.clamp(-TRIM_RANGE_DB, TRIM_RANGE_DB);
        mix.set_controls(track_id, c);
    }

    /// Sets a deck's EQ, filter and channel fader (#242).
    pub fn deck_strip(&self, track_id: &str, p: StripParams) {
        let mut mix = lock(self.player.mixer());
        let mut c = mix.controls(track_id);
        c.strip = p.clamped();
        mix.set_controls(track_id, c);
    }

    /// The DJ's main volume in dB (−40..0).
    pub fn set_main_volume(&self, db: f32) {
        let mut s = self.deck_settings();
        s.main_db = db;
        self.set_deck_settings(s);
    }

    /// Headphone volume in dB (−40..0).
    pub fn set_phones_volume(&self, db: f64) {
        let mut s = self.cue_settings();
        s.volume_db = if db.is_finite() { db } else { 0.0 };
        self.set_cue_settings(s);
    }

    /// The MASTER button: the master mix on the headphones too.
    pub fn master_cue(&self, on: bool) -> Result<(), DeckError> {
        self.cue.listen_master(on, &self.settings().cue)?;
        Ok(())
    }

    pub fn mixer_status(&self) -> MixerStatus {
        let s = self.settings();
        let xf = self.player.crossfade_secs();
        let mix = lock(self.player.mixer());
        let mut main_level = mix.main_level();
        // YouTube songs play in their own window; the mixer only runs a
        // silent deck for them, so their level comes from the window's
        // samples (#253), on the deck meter and the main meter.
        let master = mix.master_gain * mix.duck_gain() * mix.main_volume();
        for d in mix.loaded() {
            if is_youtube(&d.track_id) {
                let heard = crate::youtube::live_level(&d.track_id)
                    * d.gain
                    * d.strip.fader_gain()
                    * master;
                main_level = main_level.map(|l| l.max(heard));
            }
        }
        let trim = |id: &str| crate::loudness::db_to_gain(mix.controls(id).trim_db as f64);
        let (crossfade_from, crossfade) = mix.crossfader();
        let load_soon = if mix.parked() && mix.remaining_secs() <= xf + LOAD_SOON_SECS {
            crossfade_from.clone()
        } else {
            None
        };
        MixerStatus {
            crossfade_from,
            crossfade,
            load_soon,
            main_db: s.decks.main_db,
            phones_db: s.cue.volume_db,
            master_cue: self.cue.master_on(),
            three_band: s.decks.three_band,
            stem_filter: s.decks.stem_filter,
            main_level,
            decks: mix
                .running()
                .into_iter()
                .map(|d| {
                    let level = if is_youtube(&d.track_id) {
                        crate::youtube::live_level(&d.track_id) * trim(&d.track_id)
                    } else {
                        d.level
                    };
                    DeckLevel {
                        track_id: d.track_id,
                        level,
                    }
                })
                .collect(),
        }
    }

    /// Locks (or releases) a deck to the other deck's tempo and beats.
    pub fn deck_sync(&self, track_id: &str, on: bool) -> Result<(), DeckError> {
        if !on {
            lock(&self.dj).synced.remove(track_id);
            lock(self.player.mixer()).set_bend(track_id, 0.0);
            return Ok(());
        }
        if is_youtube(track_id) {
            return Err(DeckError::YouTube);
        }
        self.sync_step(track_id)?;
        let mut dj = lock(&self.dj);
        // One leader: the other deck stops following this one.
        dj.synced.clear();
        dj.synced.insert(track_id.to_string());
        Ok(())
    }

    /// One sync correction: tempo to the other deck's, bend (or jump) into
    /// phase while the deck runs.
    fn sync_step(&self, track_id: &str) -> Result<(), DeckError> {
        let running = lock(self.player.mixer()).running();
        let me = running.iter().find(|d| d.track_id == track_id);
        // The partner: the deck on the master that is not this one.
        let other: &RunningDeck = running
            .iter()
            .filter(|d| d.track_id != track_id)
            .max_by_key(|d| d.on_air)
            .ok_or(DeckError::NoPartner)?;
        if is_youtube(&other.track_id) {
            return Err(DeckError::YouTube);
        }
        let a_other = self.deck_beats(&other.track_id).ok_or(DeckError::NoBeats)?;
        let a_me = self.deck_beats(track_id).ok_or(DeckError::NoBeats)?;
        let me_pos = me
            .map(|d| d.position)
            .unwrap_or_else(|| self.track_hints(track_id).cue_in);
        // The partner's tempo as heard, without its own phase bend.
        let target = a_other.tempo_at(other.position) * other.rate / (1.0 + other.bend);
        let ratio = sync_ratio(a_me.tempo_at(me_pos), target).ok_or(DeckError::NoBeats)?;
        let speed = me.map(|d| d.speed).unwrap_or(1.0).max(0.1);
        let tempo = ratio / speed;
        let range = self.deck_settings().tempo_range_pct / 100.0;
        if (tempo - 1.0).abs() > range + 1e-6 {
            return Err(DeckError::TooFar);
        }
        let mut mix = lock(self.player.mixer());
        let c = mix.controls(track_id);
        if (c.tempo - tempo).abs() > 1e-6 {
            mix.set_controls(track_id, DeckControl { tempo, ..c });
        }
        let Some(me) = me.filter(|d| !d.held) else {
            return Ok(());
        };
        // Same tempo (not half or double time): the bars line up too, so
        // downbeat falls on downbeat (#303). Only a deck that is not heard
        // jumps whole beats; a deck on the master keeps its bar and the
        // silent partner jumps instead.
        let straight = (ratio * a_me.tempo_at(me_pos) - target).abs() < 1e-6 * target;
        if straight && me.on_air && other.early && !other.held {
            if let Some(d) = bar_offset(&a_other, other.position, &a_me, me.position) {
                if d.abs() > PHASE_JUMP_SECS {
                    mix.seek_track(&other.track_id, other.position + d);
                    mix.set_bend(&other.track_id, 0.0);
                    mix.set_bend(track_id, 0.0);
                    return Ok(());
                }
            }
        }
        let bars = (straight && !me.on_air)
            .then(|| bar_offset(&a_me, me.position, &a_other, other.position))
            .flatten();
        let Some(delta) =
            bars.or_else(|| phase_offset(&a_me, me.position, &a_other, other.position))
        else {
            mix.set_bend(track_id, 0.0);
            return Ok(());
        };
        if (me.early || !me.on_air) && delta.abs() > PHASE_JUMP_SECS {
            mix.seek_track(track_id, me.position + delta);
            mix.set_bend(track_id, 0.0);
        } else if delta.abs() > PHASE_OK_SECS {
            let max = if me.on_air { BEND_ON_AIR } else { BEND_SILENT };
            mix.set_bend(track_id, (delta / BEND_SECS).clamp(-max, max));
        } else {
            mix.set_bend(track_id, 0.0);
        }
        Ok(())
    }

    /// Play or pause a deck: the deck on the master pauses the music; the
    /// next song starts early on the idle deck (silent on the master).
    pub fn deck_play(&self, track_id: &str, play: bool) -> Result<(), DeckError> {
        let running = lock(self.player.mixer()).running();
        match running.iter().find(|d| d.track_id == track_id) {
            Some(d) if d.on_air => self.player.set_paused(!play),
            Some(_) => lock(self.player.mixer()).hold_early(!play),
            None if play => {
                if !running.iter().any(|d| d.on_air) {
                    return Err(DeckError::NothingPlays);
                }
                let track = self
                    .player
                    .state()
                    .playlist
                    .into_iter()
                    .find(|t| t.id == track_id)
                    .ok_or(DeckError::UnknownTrack)?;
                self.player.start_early(track);
            }
            None => {}
        }
        Ok(())
    }

    /// The deck's CUE button (#242): an early started deck goes back to
    /// where the song starts and waits there; a deck that has not started
    /// waits there anyway. The deck on the speakers is refused.
    pub fn deck_cue_point(&self, track_id: &str) -> Result<(), DeckError> {
        let from = self.track_hints(track_id).cue_in;
        let mut mix = lock(self.player.mixer());
        match mix.running().into_iter().find(|d| d.track_id == track_id) {
            Some(d) if d.on_air => Err(DeckError::OnAir),
            Some(_) => {
                mix.seek_track(track_id, from);
                mix.hold_early(true);
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// Picks the filter type of deck `lane` (0 = A, 1 = B): the stem
    /// filter or the usual low/high-pass filter (#295).
    pub fn deck_filter_type(&self, lane: usize, stem: bool) {
        let mut s = self.deck_settings();
        if let Some(x) = s.stem_filter.get_mut(lane) {
            *x = stem;
        }
        self.set_deck_settings(s);
        self.apply_filter_types();
    }

    /// Gives the songs on decks A and B the filter type of their deck
    /// (control loop), so a new song on a deck keeps the deck's choice.
    pub fn apply_filter_types(&self) {
        let types = self.settings().decks.stem_filter;
        let lanes = lock(&self.dj).lanes.clone();
        let mut mix = lock(self.player.mixer());
        for (lane, stem) in lanes.iter().zip(types) {
            let Some(id) = lane else { continue };
            let mut c = mix.controls(id);
            if c.strip.stem != stem {
                c.strip.stem = stem;
                mix.set_controls(id, c);
            }
        }
    }

    /// Songs on decks A and B, updated from what plays now and next.
    pub fn update_lanes(&self, now: Option<&str>, next: Option<&str>) -> [Option<String>; 2] {
        let mut dj = lock(&self.dj);
        dj.lanes = assign_lanes(&dj.lanes, now, next);
        dj.lanes.clone()
    }

    /// Hot cues 1-4 of a song (seconds), empty until it is analysed.
    pub fn hot_cue_times(
        &self,
        track_id: &str,
        track: Option<&crate::library::Track>,
    ) -> crate::hotcues::HotCues {
        let found = track.cloned().or_else(|| self.find_track(track_id));
        let analysis = self
            .lights
            .analysis(track_id)
            .or_else(|| found.as_ref().and_then(|t| self.lights.cached_analysis(t)));
        match (found, analysis) {
            (Some(t), Some(a)) => self.hot_cues_of(&t, &a),
            (None, Some(a)) => crate::hotcues::hot_cues(&a),
            _ => Default::default(),
        }
    }

    /// Hot cues of an analysed song: the AI's choice once it answered
    /// (asked in the background, once per song), else the rule-based cues.
    pub fn hot_cues_of(
        &self,
        track: &crate::library::Track,
        a: &Analysis,
    ) -> crate::hotcues::HotCues {
        let Some(hash) = crate::waveform::content_hash(&track.path) else {
            return crate::hotcues::hot_cues(a);
        };
        if let Some(c) = self.ai_cues.get(&hash) {
            return c;
        }
        let ask = !cfg!(test) && !a.sections.is_empty() && self.ai_cues.first_ask(&hash);
        if let (true, Ok(llm)) = (ask, self.llm()) {
            let cues = self.ai_cues.clone();
            let (track, a) = (track.clone(), a.clone());
            std::thread::spawn(move || {
                // One question at a time.
                let _busy = lock(&cues.busy);
                let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    return;
                };
                match rt.block_on(crate::aicues::ask(
                    &llm,
                    &track.title,
                    track.artist.as_deref(),
                    &a,
                )) {
                    Ok(c) => cues.put(&hash, c),
                    Err(e) => tracing::info!("no AI hot cues for {}: {e}", track.title),
                }
            });
        }
        crate::hotcues::hot_cues(a)
    }

    /// Hot cue pad `n` (0..4) of a deck (#243): a running deck jumps there
    /// and keeps playing or waiting; a deck that has not started loads
    /// there and waits for PLAY.
    pub fn deck_hot_cue(&self, track_id: &str, n: usize) -> Result<(), DeckError> {
        if is_youtube(track_id) {
            return Err(DeckError::YouTubeJump);
        }
        let track = self
            .player
            .state()
            .playlist
            .into_iter()
            .find(|t| t.id == track_id);
        let at = self
            .hot_cue_times(track_id, track.as_ref())
            .get(n)
            .copied()
            .flatten()
            .ok_or(DeckError::NoHotCue)?;
        let running = {
            let mut mix = lock(self.player.mixer());
            let running = mix.running().into_iter().any(|d| d.track_id == track_id);
            if running {
                mix.seek_track(track_id, at);
            } else if !mix.running().iter().any(|d| d.on_air) {
                return Err(DeckError::NothingPlays);
            }
            running
        };
        if !running {
            let track = track.ok_or(DeckError::UnknownTrack)?;
            self.player.start_early_at(track, at);
        }
        Ok(())
    }

    /// Puts a deck on the headphones (or takes it off): in time with the
    /// deck while it runs, else from where the deck would start.
    pub fn deck_cue(self: &Arc<Self>, track_id: &str, on: bool) -> Result<(), DeckError> {
        if !on {
            let mut dj = lock(&self.dj);
            if dj.cue.as_deref() == Some(track_id) {
                dj.cue = None;
                drop(dj);
                self.cue.stop();
            }
            return Ok(());
        }
        if is_youtube(track_id) {
            return Err(DeckError::YouTube);
        }
        let (running, audio) = {
            let mix = lock(self.player.mixer());
            let d = mix.running().into_iter().find(|d| d.track_id == track_id);
            let sound = d
                .as_ref()
                .map(|d| crate::cue::DeckSound::of(&mix, track_id, d.rate));
            (d.zip(sound), mix.deck_audio(track_id))
        };
        match (running, audio) {
            (Some((d, sound)), Some((pcm, _))) => {
                let track = self.cue_track_by_id(track_id)?;
                self.cue
                    .follow(track, pcm, d.position, &sound, &self.settings().cue)?;
            }
            _ => {
                let from = self.track_hints(track_id).cue_in;
                self.cue_play(track_id, Some(from))?;
            }
        }
        lock(&self.dj).cue = Some(track_id.to_string());
        Ok(())
    }

    fn cue_track_by_id(&self, track_id: &str) -> Result<crate::library::Track, DeckError> {
        self.player
            .state()
            .playlist
            .into_iter()
            .find(|t| t.id == track_id)
            .or_else(|| self.tracks_by_id(&[track_id.to_string()]).pop())
            .ok_or(DeckError::UnknownTrack)
    }

    /// The crossfader by hand: `amount` (0..1) of the way to the deck of
    /// `track_id` (an early started deck or one side of a running fade).
    pub fn deck_crossfade(&self, track_id: &str, amount: f64) -> Result<(), DeckError> {
        let amount = if amount.is_finite() { amount } else { 0.0 };
        let on_master = lock(self.player.mixer())
            .crossfade_manual(track_id, amount)
            .ok_or(DeckError::NotRunning)?;
        self.player.set_current_track(&on_master);
        Ok(())
    }

    /// "Load next song" on the deck that is not on the speakers (#261): a
    /// silent deck whose song was faded out gives it up, and the next song
    /// of the playlist loads there paused at its start, ready for PLAY or
    /// the crossfader.
    pub fn deck_load_next(&self) -> Result<(), DeckError> {
        let st = self.player.state();
        let cur = st.current.ok_or(DeckError::NothingPlays)?;
        let next = st.playlist.get(cur + 1).cloned().ok_or(DeckError::NoNext)?;
        {
            let mut mix = lock(self.player.mixer());
            if mix.is_fading() && !mix.release_parked() {
                return Err(DeckError::Fading);
            }
            mix.stop_early();
        }
        self.player.start_early_held(next, true);
        Ok(())
    }

    /// Sync state and headphones of a song's deck: (synced, on the headphones).
    pub fn deck_flags(&self, track_id: &str) -> (bool, bool) {
        let dj = lock(&self.dj);
        (
            dj.synced.contains(track_id),
            dj.cue.as_deref() == Some(track_id),
        )
    }

    /// Ten times a second: keeps synced decks locked and the headphones in
    /// time with their deck.
    pub(crate) fn decks_tick(&self) {
        let synced: Vec<String> = lock(&self.dj).synced.iter().cloned().collect();
        for id in synced {
            if let Err(e) = self.sync_step(&id) {
                // The partner left (end of a fade) or the tempos drifted
                // too far apart: the deck keeps its tempo and runs free.
                tracing::debug!("sync of {id} ended: {e}");
                lock(&self.dj).synced.remove(&id);
                lock(self.player.mixer()).set_bend(&id, 0.0);
            }
        }
        let Some(cue) = lock(&self.dj).cue.clone() else {
            return;
        };
        // The DJ cued another song in the library: stop following.
        if self.cue.track().map(|t| t.id) != Some(cue.clone()) {
            lock(&self.dj).cue = None;
            return;
        }
        // A song cued before its deck started plays from the same file, so
        // following its deck from now on works the same way.
        let (deck, paused) = {
            let mix = lock(self.player.mixer());
            let deck = mix.running().into_iter().find(|d| d.track_id == cue);
            let deck = deck.map(|d| {
                let sound = crate::cue::DeckSound::of(&mix, &cue, d.rate);
                (d, sound)
            });
            (deck, mix.paused)
        };
        let Some((d, sound)) = deck else { return };
        self.cue
            .follow_step(&cue, d.position, &sound, paused || d.held);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn grid(bpm: f64, offset: f64, secs: f64) -> Analysis {
        let step = 60.0 / bpm;
        let beats: Vec<f64> = (0..)
            .map(|i| offset + i as f64 * step)
            .take_while(|t| *t < secs)
            .collect();
        Analysis {
            bpm,
            beats,
            duration: secs,
            ..Default::default()
        }
    }

    /// A beat grid whose bars start on beat `first_down` (#303).
    fn bars(bpm: f64, offset: f64, secs: f64, first_down: usize) -> Analysis {
        let mut a = grid(bpm, offset, secs);
        a.downbeats = a
            .beats
            .iter()
            .skip(first_down)
            .step_by(4)
            .copied()
            .collect();
        a
    }

    #[test]
    fn bar_beat_counts_from_the_downbeat() {
        let a = bars(120.0, 0.0, 60.0, 1);
        // Beat 20 (10 s) is the fourth beat of the bar that starts on beat 17.
        let (pos, len) = a.bar_beat_at(10.25).unwrap();
        assert_eq!(len, 4);
        assert!((pos - 3.5).abs() < 1e-9, "{pos}");
        // Before the first downbeat the bar is counted back from it.
        let (pos, _) = a.bar_beat_at(0.0).unwrap();
        assert!((pos - 3.0).abs() < 1e-9, "{pos}");
        assert_eq!(grid(120.0, 0.0, 60.0).bar_beat_at(10.0), None);
    }

    #[test]
    fn bar_offset_puts_downbeat_on_downbeat() {
        let a = bars(120.0, 0.0, 60.0, 0);
        let b = bars(120.0, 0.0, 60.0, 1);
        // In phase by beat, but b's bar starts one beat later: a moves one
        // beat back (closer than three ahead).
        assert!(phase_offset(&a, 10.0, &b, 10.0).unwrap().abs() < 1e-9);
        let d = bar_offset(&a, 10.0, &b, 10.0).unwrap();
        assert!((d - (-0.5)).abs() < 1e-9, "{d}");
        assert!(bar_offset(&a, 10.0 + d, &b, 10.0).unwrap().abs() < 1e-9);
        // Half a beat off plus two beats.
        let c = bars(120.0, 0.25, 60.0, 2);
        let d = bar_offset(&a, 10.0, &c, 10.0).unwrap();
        assert!(bar_offset(&a, 10.0 + d, &c, 10.0).unwrap().abs() < 1e-9);
        assert!(phase_offset(&a, 10.0 + d, &c, 10.0).unwrap().abs() < 1e-9);
    }

    #[test]
    fn songs_keep_their_deck() {
        let none = [None, None];
        let ab = assign_lanes(&none, Some("a"), Some("b"));
        assert_eq!(ab, [Some("a".into()), Some("b".into())]);
        // b plays now, c comes next: b stays on deck B, c takes deck A.
        let cb = assign_lanes(&ab, Some("b"), Some("c"));
        assert_eq!(cb, [Some("c".into()), Some("b".into())]);
        assert_eq!(assign_lanes(&cb, None, None), none);
    }

    #[test]
    fn ratio_takes_half_or_double_time_when_closer() {
        assert!((sync_ratio(120.0, 124.0).unwrap() - 124.0 / 120.0).abs() < 1e-9);
        assert!((sync_ratio(62.0, 124.0).unwrap() - 1.0).abs() < 1e-9);
        assert!((sync_ratio(250.0, 124.0).unwrap() - 248.0 / 250.0).abs() < 1e-9);
        assert_eq!(sync_ratio(0.0, 124.0), None);
    }

    #[test]
    fn phase_offset_moves_within_half_a_beat() {
        let a = grid(120.0, 0.0, 60.0); // beats every 0.5 s
        let b = grid(120.0, 0.1, 60.0); // 0.1 s later
                                        // Same time in both songs: b's beat phase lags 0.2 of a beat.
        let d = phase_offset(&a, 10.0, &b, 10.0).unwrap();
        assert!((d - (-0.1)).abs() < 1e-6, "{d}");
        // Moving a by d brings its phase onto b's.
        assert!(phase_offset(&a, 10.0 + d, &b, 10.0).unwrap().abs() < 1e-6);
        // 0.4 s off is closer the other way round (-0.1 s).
        let c = grid(120.0, 0.4, 60.0);
        let d = phase_offset(&a, 10.0, &c, 10.0).unwrap();
        assert!((d - 0.1).abs() < 1e-6, "{d}");
    }

    #[test]
    fn settings_keep_the_range_sane() {
        let s = DeckSettings {
            tempo_range_pct: 200.0,
            main_db: 9.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!(s.tempo_range_pct, MAX_TEMPO_RANGE_PCT);
        assert_eq!(s.main_db, MAIN_MAX_DB);
        let s = DeckSettings {
            tempo_range_pct: f64::NAN,
            main_db: f32::NAN,
            ..Default::default()
        }
        .clamped();
        assert_eq!(s.tempo_range_pct, DEFAULT_TEMPO_RANGE_PCT);
        assert_eq!(s.main_db, 0.0);
        assert_eq!(DeckSettings::default().tempo_range_pct, 8.0);
    }

    pub(crate) fn tone(dir: &std::path::Path, id: &str, secs: f64) -> crate::library::Track {
        let path = dir.join(format!("{id}.wav"));
        let rate = 8_000u32;
        let frames = (secs * rate as f64) as u32;
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + frames * 4).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * 4).to_le_bytes());
        b.extend_from_slice(&4u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(frames * 4).to_le_bytes());
        for i in 0..frames {
            let v = ((i as f64 * 0.3).sin() * 2000.0) as i16;
            b.extend_from_slice(&v.to_le_bytes());
            b.extend_from_slice(&v.to_le_bytes());
        }
        std::fs::write(&path, b).unwrap();
        crate::library::Track {
            id: id.into(),
            path,
            title: id.to_uppercase(),
            artist: None,
            album: None,
            genre: None,
            year: None,
            duration_secs: secs,
        }
    }

    pub(crate) fn wait_for(cond: impl Fn() -> bool) {
        let start = std::time::Instant::now();
        while !cond() {
            assert!(start.elapsed().as_secs() < 10, "timeout");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    pub(crate) fn render(e: &Engine, secs: f64) {
        let mut mix = lock(e.player.mixer());
        let mut buf = vec![0.0; 2 * (mix.rate as f64 * secs) as usize];
        mix.render(&mut buf);
    }

    #[test]
    fn each_deck_keeps_its_filter_type() {
        let dir = tempfile::tempdir().unwrap();
        let e = Arc::new(Engine::headless(Some(dir.path().join("settings.json"))));
        let (a, b) = (tone(dir.path(), "a", 20.0), tone(dir.path(), "b", 20.0));
        e.player.set_playlist(vec![a, b]);
        e.player
            .switch_to(0, crate::player::Transition::Cut)
            .unwrap();
        wait_for(|| !lock(e.player.mixer()).running().is_empty());
        assert_eq!(e.wave_decks().lanes, [Some("a".into()), Some("b".into())]);
        e.deck_filter_type(1, true);
        let stem = |id: &str| lock(e.player.mixer()).controls(id).strip.stem;
        assert!(!stem("a") && stem("b"));
        assert_eq!(e.deck_settings().stem_filter, [false, true]);
        // A knob move from the screen that forgets the type keeps it.
        e.deck_strip("b", crate::strip::StripParams::default());
        e.apply_filter_types();
        assert!(stem("b"));
    }

    #[test]
    fn early_start_cue_and_crossfader_on_the_engine() {
        let dir = tempfile::tempdir().unwrap();
        let e = Arc::new(Engine::headless(Some(dir.path().join("settings.json"))));
        let (a, b) = (tone(dir.path(), "a", 20.0), tone(dir.path(), "b", 20.0));
        e.player.set_playlist(vec![a, b]);
        // Nothing plays yet: no early start.
        assert_eq!(e.deck_play("b", true), Err(DeckError::NothingPlays));
        e.player
            .switch_to(0, crate::player::Transition::Cut)
            .unwrap();
        wait_for(|| {
            e.player.state().current == Some(0) && !lock(e.player.mixer()).running().is_empty()
        });

        e.deck_play("b", true).unwrap();
        let early = || {
            lock(e.player.mixer())
                .running()
                .into_iter()
                .find(|d| d.track_id == "b")
        };
        wait_for(|| early().is_some());
        render(&e, 1.0);
        let d = early().unwrap();
        assert!(d.early && !d.on_air && d.position > 0.9);
        let lanes = e.wave_decks();
        let next = lanes.next.unwrap();
        assert!(next.early && next.track_id == "b");
        assert_eq!(lanes.tempo_range_pct, 8.0);

        // Tempo within the range, gain, flags on the lane.
        e.deck_tempo("b", 12.0).unwrap();
        e.deck_trim("b", -30.0);
        let c = lock(e.player.mixer()).controls("b");
        assert!((c.tempo - 1.08).abs() < 1e-9);
        assert_eq!(c.trim_db, -TRIM_RANGE_DB);

        // Headphones follow the early deck.
        assert!(matches!(
            e.deck_cue("b", true),
            Err(DeckError::Cue(CueError::NoDevice))
        ));
        e.set_cue_settings(crate::cue::CueSettings {
            device: Some("Headphones".into()),
            volume_db: 0.0,
        });
        e.deck_cue("b", true).unwrap();
        assert_eq!(e.deck_flags("b"), (false, true));
        render(&e, 1.0);
        e.decks_tick();
        let pos = early().unwrap().position;
        assert!((e.cue.status().position_secs - pos).abs() < 0.05);
        // The headphones hear the deck's gain, EQ and filter, not its
        // channel fader (#310).
        let cue_control = || lock(e.cue.mixer()).controls("b");
        assert_eq!(cue_control().trim_db, -TRIM_RANGE_DB);
        e.deck_trim("b", 4.0);
        let strip = crate::strip::StripParams {
            volume: 0.2,
            eq_db: [-8.0, 0.0, 3.0],
            filter: -0.4,
            stem: false,
        };
        e.deck_strip("b", strip);
        e.decks_tick();
        let c = cue_control();
        assert_eq!(c.trim_db, 4.0);
        assert_eq!(
            c.strip,
            crate::strip::StripParams {
                volume: 1.0,
                ..strip
            }
        );
        assert!((c.tempo - early().unwrap().rate).abs() < 1e-9);

        // Pause the early deck, then mix it in by hand.
        e.deck_play("b", false).unwrap();
        assert!(early().unwrap().held);
        e.deck_play("b", true).unwrap();
        e.deck_crossfade("b", 0.5).unwrap();
        assert!(lock(e.player.mixer()).is_fading());
        assert_eq!(e.player.state().current, Some(1));
        e.deck_crossfade("b", 1.0).unwrap();
        assert!(lock(e.player.mixer()).parked());
        assert_eq!(e.player.state().current, Some(1));
        let st = e.mixer_status();
        assert_eq!(
            (st.crossfade_from.as_deref(), st.crossfade),
            (Some("a"), 1.0)
        );
        // "Load next song" frees A's deck and loads the next song there.
        assert_eq!(e.deck_load_next(), Err(DeckError::NoNext));
        lock(e.player.mixer()).release_parked();
        // Nothing runs on A's side: the crossfader only turns B down.
        e.deck_crossfade("a", 0.5).unwrap();
        assert_eq!(e.mixer_status().crossfade, 0.5);
    }

    #[test]
    fn hot_cues_load_a_waiting_deck_and_jump_on_a_running_one() {
        use crate::analysis::{Section, SectionKind};
        let dir = tempfile::tempdir().unwrap();
        let e = Arc::new(Engine::headless(Some(dir.path().join("settings.json"))));
        let (a, b) = (tone(dir.path(), "a", 40.0), tone(dir.path(), "b", 40.0));
        let part = |start, end, kind| Section {
            start,
            end,
            kind,
            energy: 0.5,
        };
        e.lights.store_analysis(
            &b,
            Analysis {
                duration: 40.0,
                sections: vec![
                    part(0.0, 5.0, SectionKind::Intro),
                    part(5.0, 14.0, SectionKind::Verse),
                    part(14.0, 40.0, SectionKind::Chorus),
                ],
                ..Default::default()
            },
            true,
        );
        e.lights.store_analysis(
            &a,
            Analysis {
                duration: 40.0,
                sections: vec![
                    part(0.0, 10.0, SectionKind::Intro),
                    part(10.0, 40.0, SectionKind::Chorus),
                ],
                ..Default::default()
            },
            true,
        );
        e.player.set_playlist(vec![a, b]);
        assert_eq!(e.deck_hot_cue("b", 0), Err(DeckError::NothingPlays));
        e.player
            .switch_to(0, crate::player::Transition::Cut)
            .unwrap();
        wait_for(|| !lock(e.player.mixer()).running().is_empty());
        let deck = |id: &str| {
            lock(e.player.mixer())
                .running()
                .into_iter()
                .find(|d| d.track_id == id)
        };

        // The waiting deck loads at cue 1 and holds there.
        e.deck_hot_cue("b", 0).unwrap();
        wait_for(|| deck("b").is_some());
        render(&e, 0.5);
        let d = deck("b").unwrap();
        assert!(d.early && d.held, "{d:?}");
        assert!((d.position - 5.0).abs() < 0.01, "{}", d.position);
        // Cue 2 jumps and keeps it waiting.
        e.deck_hot_cue("b", 1).unwrap();
        let d = deck("b").unwrap();
        assert!(d.held && (d.position - 14.0).abs() < 0.01);
        assert_eq!(e.deck_hot_cue("b", 3), Err(DeckError::NoHotCue));
        // The deck on the speakers jumps and plays on.
        e.deck_hot_cue("a", 0).unwrap();
        let d = deck("a").unwrap();
        assert!(d.on_air && (d.position - 10.0).abs() < 0.01, "{d:?}");
        let yt = crate::youtube::track("aaaaaaaaaaa", Some("A".into()), None, 100.0).id;
        assert_eq!(e.deck_hot_cue(&yt, 0), Err(DeckError::YouTubeJump));
    }

    #[test]
    fn youtube_decks_have_no_tempo_sync_or_cue() {
        let e = Arc::new(Engine::headless(None));
        let id = crate::youtube::track("aaaaaaaaaaa", Some("A".into()), None, 100.0).id;
        assert_eq!(e.deck_tempo(&id, 2.0), Err(DeckError::YouTube));
        assert_eq!(e.deck_sync(&id, true), Err(DeckError::YouTube));
        assert_eq!(e.deck_cue(&id, true), Err(DeckError::YouTube));
        // Gain works (the video follows the deck's volume).
        e.deck_trim(&id, -6.0);
        assert_eq!(lock(e.player.mixer()).controls(&id).trim_db, -6.0);
    }

    #[test]
    fn sync_locks_tempo_and_phase_of_the_early_deck() {
        let dir = tempfile::tempdir().unwrap();
        let e = Arc::new(Engine::headless(Some(dir.path().join("settings.json"))));
        let (a, b) = (tone(dir.path(), "a", 30.0), tone(dir.path(), "b", 30.0));
        e.lights.store_analysis(&a, bars(124.0, 0.0, 30.0, 0), true);
        e.lights
            .store_analysis(&b, bars(122.0, 0.13, 30.0, 2), true);
        e.player.set_playlist(vec![a, b]);
        e.player
            .switch_to(0, crate::player::Transition::Cut)
            .unwrap();
        wait_for(|| !lock(e.player.mixer()).running().is_empty());
        e.deck_play("b", true).unwrap();
        wait_for(|| lock(e.player.mixer()).running().len() == 2);
        render(&e, 2.0);
        e.deck_sync("b", true).unwrap();
        assert_eq!(e.deck_flags("b"), (true, false));
        let tempo = lock(e.player.mixer()).controls("b").tempo;
        assert!((tempo - 124.0 / 122.0).abs() < 1e-6, "{tempo}");
        // In phase: the beats of b fall on the beats of a.
        for _ in 0..20 {
            render(&e, 0.1);
            e.decks_tick();
        }
        let run = lock(e.player.mixer()).running();
        let (da, db) = (&run[0], &run[1]);
        let off = phase_offset(
            &e.deck_beats("b").unwrap(),
            db.position,
            &e.deck_beats("a").unwrap(),
            da.position,
        )
        .unwrap();
        assert!(off.abs() < 0.01, "{off}");
        // And the bars: downbeat on downbeat (#303).
        let bar = bar_offset(
            &e.deck_beats("b").unwrap(),
            db.position,
            &e.deck_beats("a").unwrap(),
            da.position,
        )
        .unwrap();
        assert!(bar.abs() < 0.01, "{bar}");
        // Moving the tempo by hand ends the sync.
        e.deck_tempo("b", 0.0).unwrap();
        assert_eq!(e.deck_flags("b"), (false, false));
    }

    #[test]
    fn sync_needs_a_partner_with_beats() {
        let e = Engine::headless(None);
        assert_eq!(e.deck_sync("x", true), Err(DeckError::NoPartner));
        assert_eq!(e.deck_flags("x"), (false, false));
    }
}
