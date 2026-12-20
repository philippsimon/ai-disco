//! Background analysis (#180): one worker builds the waveform and the beat
//! analysis of every song that has none yet, most urgent first: the songs
//! on the decks, the next song and the song on the headphones, then the rest
//! of the playlist, then the library. A song that becomes urgent (pulled to
//! the top of the playlist) interrupts a less urgent one. While a song is decoded its waveform grows
//! piece by piece, so the deck display fills in live.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::analysis::{analyze, analyze_partial};
use crate::decode::{decode_native, resample_stereo, Pcm};
use crate::engine::{lock, Engine};
use crate::library::Track;
use crate::waveform::POINTS_PER_SEC;
use crate::waveform::{content_hash, WaveBuilder, WaveCache, WaveSettings, Waveform};

/// How often a growing waveform is published to the display.
const PUBLISH_EVERY: Duration = Duration::from_millis(200);
/// How often a less urgent job checks whether an urgent song waits.
const CHECK_EVERY: Duration = Duration::from_millis(250);
/// How often an idle worker looks whether the playlist changed.
const IDLE: Duration = Duration::from_millis(500);
/// An idle worker searches for work at least this often.
const RECHECK: Duration = Duration::from_secs(60);
/// Finished waveforms kept in memory for the display.
const KEEP_READY: usize = 16;
/// Audio needed before the first partial analysis of a song (#229).
pub(crate) const PARTIAL_FIRST_SECS: f64 = 10.0;
/// Audio added before the next partial analysis of the same song.
pub(crate) const PARTIAL_STEP_SECS: f64 = 15.0;

/// State of the background analysis.
pub struct Analyzer {
    state: Mutex<State>,
    wake: Condvar,
    cache: Option<WaveCache>,
    /// A partial analysis runs on its helper thread (#229).
    partial_busy: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    /// Song being analysed now: (track id, waveform so far, expected length).
    current: Option<(String, Arc<Waveform>, f64)>,
    /// Finished waveforms by content hash (all of them without a cache dir).
    ready: HashMap<String, Arc<Waveform>>,
    /// Content hashes with waveform and analysis on disk.
    done: HashSet<String>,
    /// Songs that cannot be decoded, by track id.
    failed: HashSet<String>,
    /// Counts library refreshes and settings changes.
    generation: u64,
    /// Waveforms of the part heard so far of songs captured elsewhere
    /// (YouTube, #229), by content hash, until their full one is stored.
    partial_waves: HashMap<String, Arc<Waveform>>,
}

impl Analyzer {
    pub fn new(cache: Option<WaveCache>) -> Self {
        Self {
            state: Mutex::new(State::default()),
            wake: Condvar::new(),
            cache,
            partial_busy: Arc::default(),
        }
    }

    /// Wakes the worker (the playlist or the library changed).
    pub fn poke(&self) {
        lock(&self.state).generation += 1;
        self.wake.notify_all();
    }

    fn idle(&self) {
        let st = lock(&self.state);
        let _ = self.wake.wait_timeout(st, IDLE);
    }

    fn has_wave(&self, hash: &str) -> bool {
        lock(&self.state).ready.contains_key(hash)
            || self.cache.as_ref().is_some_and(|c| c.has(hash))
    }

    /// The finished waveform of a song, from memory or disk.
    fn finished(&self, hash: &str) -> Option<Arc<Waveform>> {
        if let Some(w) = lock(&self.state).ready.get(hash) {
            return Some(w.clone());
        }
        let w = Arc::new(self.cache.as_ref()?.get(hash)?);
        self.keep(hash, w.clone());
        Some(w)
    }

    /// Stores a waveform made elsewhere (YouTube songs, #183).
    pub(crate) fn store(&self, hash: &str, wave: Waveform) {
        let wave = Arc::new(wave);
        if let Some(c) = &self.cache {
            c.put(hash, &wave);
        }
        self.keep(hash, wave);
        let mut st = lock(&self.state);
        st.partial_waves.remove(hash);
        st.done.insert(hash.to_string());
    }

    /// Stores the waveform of the part heard so far of a song captured
    /// elsewhere (YouTube, #229).
    fn store_partial(&self, hash: &str, wave: Waveform) {
        let mut st = lock(&self.state);
        if st.done.contains(hash) {
            return;
        }
        if st.partial_waves.len() >= KEEP_READY && !st.partial_waves.contains_key(hash) {
            st.partial_waves.clear();
        }
        st.partial_waves.insert(hash.to_string(), Arc::new(wave));
    }

    fn keep(&self, hash: &str, w: Arc<Waveform>) {
        let mut st = lock(&self.state);
        if self.cache.is_some() && st.ready.len() >= KEEP_READY {
            st.ready.clear();
        }
        st.ready.insert(hash.to_string(), w);
    }
}

/// One deck lane of the display.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckWave {
    pub track_id: String,
    pub title: String,
    pub artist: Option<String>,
    pub position_secs: f64,
    pub duration_secs: f64,
    /// The deck is audible and moving.
    pub playing: bool,
    /// Current volume of the deck in the mix (0..1).
    pub gain: f32,
    pub bpm: Option<f64>,
    /// Musical key (#242), once analysed.
    pub key: Option<crate::key::KeyInfo>,
    /// The DJ's deck controls (#240): tempo in percent, gain trim in dB.
    pub tempo_pct: f64,
    /// Song seconds per second right now (tempo, automix tempo matching,
    /// sync bend): the live waveform scales its window by it (#254).
    pub rate: f64,
    pub trim_db: f32,
    /// EQ, filter and channel fader (#242).
    pub strip: crate::strip::StripParams,
    /// Locked to the other deck's tempo and beats.
    pub synced: bool,
    /// Plays on the headphones.
    pub cue: bool,
    /// Started early on the idle deck, not mixed in yet.
    pub early: bool,
    /// An early started deck that the DJ paused.
    pub held: bool,
    /// YouTube song: no tempo, sync or headphones.
    pub youtube: bool,
    /// Hot cues 1-4 (seconds) once the song is analysed; the AI's choice
    /// replaces the rule-based one when it answers (#243).
    pub hot_cues: crate::hotcues::HotCues,
    /// Stems the DJ hears (vocals, melody, bass, drums) once the deck has
    /// the song's stems (#244); `None` hides the stem buttons.
    pub stems: Option<[bool; 4]>,
}

/// Both lanes: the playing (or outgoing) song and the incoming or next one.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaveDecks {
    pub now: Option<DeckWave>,
    pub next: Option<DeckWave>,
    /// Song analysed in the background right now, and how far (0..1).
    pub analysing: Option<String>,
    pub progress: Option<f64>,
    /// Range of the tempo controls in percent (±, #240).
    pub tempo_range_pct: f64,
    /// Songs on the fixed decks A and B (#245): a song keeps its deck.
    pub lanes: [Option<String>; 2],
}

/// Waveform and beats of one song from point `from` on. The lanes are hex
/// strings, two digits per point (much smaller than JSON number arrays).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaveView {
    pub track_id: String,
    pub points_per_sec: u32,
    pub from: usize,
    pub peak: String,
    pub low: String,
    pub mid: String,
    pub high: String,
    /// Points known so far (all of them once `complete`).
    pub length: usize,
    pub complete: bool,
    pub bpm: Option<f64>,
    /// Beat grid used by the light show and beat-matched mixes.
    pub beats: Vec<f64>,
    pub downbeats: Vec<f64>,
    /// The beats come from the analysis of the whole song; false while
    /// they are those of the part analysed so far (or none yet, #229).
    pub analysed: bool,
    /// Song parts (intro, verse, chorus, ...) for the overview (#243).
    pub sections: Vec<crate::analysis::Section>,
    /// Hot cues 1-4 in seconds (#243); empty until the song is analysed.
    pub hot_cues: crate::hotcues::HotCues,
    /// Peak lanes of the stems once the song is separated (#244).
    pub stems: Option<crate::stems::StemLanes>,
}

impl Engine {
    pub fn wave_settings(&self) -> WaveSettings {
        self.settings().waves
    }

    pub fn set_wave_settings(&self, s: WaveSettings) {
        self.update_settings(|x| x.waves = s.clamped());
        self.waves.poke();
    }

    pub(crate) fn find_track(&self, id: &str) -> Option<Track> {
        let st = self.player.state();
        st.playlist
            .into_iter()
            .find(|t| t.id == id)
            .or_else(|| lock(&self.library).iter().find(|t| t.id == id).cloned())
    }

    /// The two lanes of the deck display.
    pub fn wave_decks(&self) -> WaveDecks {
        let st = self.player.state();
        let (audible, running, controls) = {
            let mix = lock(self.player.mixer());
            let running = mix.running();
            let ids = st.playlist.iter().map(|t| t.id.clone());
            let controls: std::collections::HashMap<String, crate::mixer::DeckControl> =
                ids.map(|id| (id.clone(), mix.controls(&id))).collect();
            (mix.audible(), running, controls)
        };
        let lane = |id: &str, pos: f64, playing: bool, gain: f32| -> Option<DeckWave> {
            let t = st
                .playlist
                .iter()
                .find(|t| t.id == id)
                .cloned()
                .or_else(|| self.find_track(id))?;
            let full = self.lights.cached_analysis(&t);
            let hot_cues = full
                .as_ref()
                .map(|a| self.hot_cues_of(&t, a))
                .unwrap_or_default();
            let analysis = full.or_else(|| self.lights.partial(&t.id).map(|p| p.0));
            let bpm = analysis.as_ref().and_then(|a| a.display_bpm());
            let key = analysis
                .as_ref()
                .and_then(|a| a.key)
                .map(crate::key::KeyInfo::from);
            let c = controls.get(id).copied().unwrap_or_default();
            let run = running.iter().find(|d| d.track_id == id);
            let (synced, cue) = self.deck_flags(id);
            Some(DeckWave {
                track_id: t.id.clone(),
                title: t.title.clone(),
                artist: t.artist.clone(),
                position_secs: pos,
                duration_secs: t.duration_secs,
                playing,
                gain,
                bpm,
                key,
                tempo_pct: (c.tempo - 1.0) * 100.0,
                rate: run.map_or(c.tempo, |d| d.rate),
                trim_db: c.trim_db,
                strip: c.strip,
                synced,
                cue,
                early: run.is_some_and(|d| d.early),
                held: run.is_some_and(|d| d.held),
                youtube: crate::youtube::video_of_track(id).is_some(),
                hot_cues,
                stems: self.deck_stems(id),
            })
        };
        let playing = !st.paused;
        // `audible` lists the active deck first: during a fade that is the
        // incoming song, the outgoing one follows.
        let (now, mut next) = match audible.as_slice() {
            [(i, ip, ig), (o, op, og)] => (lane(o, *op, playing, *og), lane(i, *ip, playing, *ig)),
            [(id, p, g)] => (lane(id, *p, playing, *g), None),
            _ => {
                let cur = st.current.and_then(|i| st.playlist.get(i));
                (
                    cur.and_then(|t| lane(&t.id, st.position_secs, false, 0.0)),
                    None,
                )
            }
        };
        if next.is_none() {
            // The next song runs early on the idle deck (#240), or the
            // crossfader was pulled all the way over and the other song
            // runs on silently (#261).
            let shown = now.as_ref().map(|d| d.track_id.clone());
            next = running
                .iter()
                .find(|d| d.early || shown.as_deref().is_some_and(|n| n != d.track_id))
                .and_then(|d| lane(&d.track_id, d.position, playing && !d.held, 0.0));
        }
        if next.is_none() {
            let after = st.current.map_or(0, |i| i + 1);
            next = st.playlist.get(after).and_then(|t| {
                let cue = self.track_hints(&t.id).cue_in;
                lane(&t.id, cue, false, 0.0)
            });
        }
        let ws = lock(&self.waves.state);
        let (analysing, progress) = match &ws.current {
            Some((id, w, len)) => (
                Some(id.clone()),
                Some((w.duration_secs() / len.max(0.1)).clamp(0.0, 1.0)),
            ),
            None => (None, None),
        };
        drop(ws);
        let lanes = self.update_lanes(
            now.as_ref().map(|d| d.track_id.as_str()),
            next.as_ref().map(|d| d.track_id.as_str()),
        );
        WaveDecks {
            now,
            next,
            analysing,
            progress,
            tempo_range_pct: self.deck_settings().tempo_range_pct,
            lanes,
        }
    }

    /// Waveform and beats of a song from point `from` on; `None` while
    /// nothing of it is analysed.
    pub fn waveform(&self, track_id: &str, from: usize) -> Option<WaveView> {
        let track = self.find_track(track_id)?;
        let full = self.lights.cached_analysis(&track);
        let analysed = full.is_some();
        // While the song is analysed: the beats of the part done so far.
        let analysis = full.or_else(|| self.lights.partial(track_id).map(|p| p.0));
        let hash = content_hash(&track.path)?;
        let partial = {
            let st = lock(&self.waves.state);
            st.current
                .as_ref()
                .filter(|(id, _, _)| id == track_id)
                .map(|(_, w, _)| w.clone())
                .or_else(|| st.partial_waves.get(&hash).cloned())
        };
        let (wave, complete) = match partial {
            Some(w) => (w, false),
            None => (self.waves.finished(&hash)?, true),
        };
        let from = from.min(wave.len());
        Some(WaveView {
            track_id: track.id.clone(),
            points_per_sec: POINTS_PER_SEC,
            from,
            peak: hex::encode(&wave.peak[from..]),
            low: hex::encode(&wave.low[from..]),
            mid: hex::encode(&wave.mid[from..]),
            high: hex::encode(&wave.high[from..]),
            length: wave.len(),
            complete,
            bpm: analysis.as_ref().and_then(|a| a.display_bpm()),
            beats: analysis
                .as_ref()
                .map(|a| a.beats.clone())
                .unwrap_or_default(),
            downbeats: analysis
                .as_ref()
                .map(|a| a.downbeats.clone())
                .unwrap_or_default(),
            sections: analysis
                .as_ref()
                .filter(|_| analysed)
                .map(|a| a.sections.clone())
                .unwrap_or_default(),
            hot_cues: analysis
                .as_ref()
                .filter(|_| analysed)
                .map(|a| self.hot_cues_of(&track, a))
                .unwrap_or_default(),
            stems: complete.then(|| self.stem_lanes(&hash, from)).flatten(),
            analysed,
        })
    }

    /// Songs that play now or next: analysed first and never interrupted.
    pub(crate) fn urgent_tracks(&self) -> Vec<Track> {
        let st = self.player.state();
        let mut ids: Vec<String> = lock(self.player.mixer())
            .audible()
            .into_iter()
            .map(|(id, _, _)| id)
            .collect();
        let after = st.current.map_or(0, |i| i + 1);
        ids.extend(
            st.current
                .and_then(|i| st.playlist.get(i))
                .map(|t| t.id.clone()),
        );
        ids.extend(st.playlist.get(after).map(|t| t.id.clone()));
        let mut out: Vec<Track> = Vec::new();
        for id in ids {
            if out.iter().all(|t| t.id != id) {
                if let Some(t) = st.playlist.iter().find(|t| t.id == id) {
                    out.push(t.clone());
                }
            }
        }
        // The song on the headphones (#203): the DJ looks at its waveform.
        if let Some(t) = self.cue.track() {
            if out.iter().all(|x| x.id != t.id) {
                out.push(t);
            }
        }
        out
    }

    /// True when the song has no waveform or no analysis yet.
    fn needs_analysis(&self, track: &Track) -> bool {
        // YouTube songs are analysed by their webview (`youtube.rs`).
        if crate::youtube::is_youtube(track) {
            return false;
        }
        let w = &self.waves;
        if lock(&w.state).failed.contains(&track.id) {
            return false;
        }
        let Some(hash) = content_hash(&track.path) else {
            lock(&w.state).failed.insert(track.id.clone());
            return false;
        };
        if lock(&w.state).done.contains(&hash) {
            return false;
        }
        if w.has_wave(&hash) && self.lights.has_analysis(track) {
            lock(&w.state).done.insert(hash);
            return false;
        }
        true
    }

    /// The most urgent song that still needs an analysis, and whether it is
    /// urgent (plays now or next).
    pub(crate) fn next_wave_job(&self) -> Option<(Track, bool)> {
        if let Some(t) = self
            .urgent_tracks()
            .into_iter()
            .find(|t| self.needs_analysis(t))
        {
            return Some((t, true));
        }
        let st = self.player.state();
        let start = st.current.map_or(0, |i| i + 2);
        let rest = st
            .playlist
            .iter()
            .skip(start)
            .chain(st.playlist.iter().take(start));
        for t in rest {
            if self.needs_analysis(t) {
                return Some((t.clone(), false));
            }
        }
        if !self.settings().waves.library {
            return None;
        }
        let library = lock(&self.library).clone();
        library
            .into_iter()
            .find(|t| self.needs_analysis(t))
            .map(|t| (t, false))
    }

    /// Analyses the part of a song heard so far (`mono()` at `rate`, covering
    /// the span `covered` of the song) on a helper thread and hands it to
    /// the light show and the deck display (#229); with `wave` it also
    /// builds the waveform of that part. False (and nothing happens) while
    /// the previous partial analysis still runs.
    pub(crate) fn partial_analysis(
        &self,
        track: &Track,
        mono: impl FnOnce() -> Vec<f32>,
        rate: u32,
        covered: (f64, f64),
        wave: bool,
    ) -> bool {
        let busy = self.waves.partial_busy.clone();
        if busy.swap(true, Ordering::AcqRel) {
            return false;
        }
        let mono = mono();
        let (lights, waves, track) = (self.lights.clone(), self.waves.clone(), track.clone());
        let spawned = std::thread::Builder::new()
            .name("partial-analysis".into())
            .spawn(move || {
                if wave {
                    if let Some(hash) = content_hash(&track.path) {
                        let stereo: Vec<f32> = mono.iter().flat_map(|s| [*s, *s]).collect();
                        let mut b = WaveBuilder::new();
                        b.push(&stereo, rate);
                        waves.store_partial(&hash, b.finish());
                    }
                }
                let a = analyze_partial(&mono, rate as f64);
                drop(mono);
                // The full analysis may have arrived in the meantime.
                if !lights.has_analysis(&track) {
                    lights.offer_partial(&track.id, a, covered);
                }
                busy.store(false, Ordering::Release);
            });
        if spawned.is_err() {
            self.waves.partial_busy.store(false, Ordering::Release);
            return false;
        }
        true
    }

    /// True when an urgent song other than `id` waits for its analysis.
    fn urgent_waiting(&self, id: &str) -> bool {
        self.urgent_tracks()
            .iter()
            .any(|t| t.id != id && self.needs_analysis(t))
    }

    /// Decodes one song, publishing its growing waveform, then analyses its
    /// beats. A less urgent song stops when an urgent one comes up (it is
    /// picked up again later). Returns false if it was interrupted.
    pub(crate) fn run_wave_job(&self, track: &Track, urgent: bool) -> bool {
        let w = &self.waves;
        let Some(hash) = content_hash(&track.path) else {
            return true;
        };
        let expected = if track.duration_secs > 0.0 {
            track.duration_secs
        } else {
            crate::decode::probe_duration(&track.path).unwrap_or(0.0)
        };
        lock(&w.state).current = Some((track.id.clone(), Arc::default(), expected));
        let mut builder = WaveBuilder::new();
        let mut published = Instant::now();
        let mut checked: Option<Instant> = None;
        // Songs that play now or next get beats piece by piece too (#229):
        // the part decoded so far is analysed on a helper thread.
        let mut mono: Vec<f32> = Vec::new();
        let mut analysed_up_to = 0.0;
        let decoded = decode_native(&track.path, |stereo, rate| {
            builder.push(stereo, rate);
            if urgent {
                mono.extend(
                    stereo
                        .chunks(2)
                        .map(|f| f.iter().sum::<f32>() / f.len() as f32),
                );
                let secs = mono.len() as f64 / rate as f64;
                if partial_due(analysed_up_to, secs)
                    && self.partial_analysis(track, || mono.clone(), rate, (0.0, secs), false)
                {
                    analysed_up_to = secs;
                }
            }
            if published.elapsed() >= PUBLISH_EVERY {
                published = Instant::now();
                if let Some(c) = lock(&w.state).current.as_mut() {
                    c.1 = Arc::new(builder.snapshot());
                }
            }
            if !urgent && checked.is_none_or(|c| c.elapsed() >= CHECK_EVERY) {
                checked = Some(Instant::now());
                return !self.urgent_waiting(&track.id);
            }
            true
        });
        let (stereo, rate) = match decoded {
            Ok(d) => d,
            Err(crate::Error::Cancelled) => {
                lock(&w.state).current = None;
                return false;
            }
            Err(e) => {
                tracing::warn!("cannot analyse {}: {e}", track.title);
                let mut st = lock(&w.state);
                st.failed.insert(track.id.clone());
                st.current = None;
                return true;
            }
        };
        drop(mono);
        let wave = Arc::new(builder.finish());
        if let Some(c) = &w.cache {
            c.put(&hash, &wave);
        }
        w.keep(&hash, wave);
        // The waveform is complete; the beats follow.
        lock(&w.state).current = None;
        if !self.lights.has_analysis(track) && !self.lights.is_analyzing(&track.id) {
            let pcm = Pcm {
                rate: self.rate,
                samples: resample_stereo(&stereo, rate, self.rate),
            };
            drop(stereo);
            let a = analyze(&pcm);
            let in_playlist = self
                .player
                .state()
                .playlist
                .iter()
                .any(|t| t.id == track.id);
            self.lights.store_analysis(track, a, in_playlist);
        }
        lock(&w.state).done.insert(hash);
        true
    }
}

/// True when a song with `secs` of audio heard (and a partial analysis up
/// to `done` seconds) is due for its next partial analysis (#229).
pub(crate) fn partial_due(done: f64, secs: f64) -> bool {
    if done <= 0.0 {
        secs >= PARTIAL_FIRST_SECS
    } else {
        secs - done >= PARTIAL_STEP_SECS
    }
}

/// Starts the background analysis worker; it ends with the engine.
pub(crate) fn spawn_worker(engine: Weak<Engine>) {
    let spawned = std::thread::Builder::new()
        .name("background-analysis".into())
        .spawn(move || {
            // What the last search for work saw; searched again when the
            // playlist, the library or the settings change, or after a while.
            let mut idle_since: Option<(u64, Instant)> = None;
            loop {
                let Some(e) = engine.upgrade() else { return };
                let sig = e.wave_signature();
                if let Some((s, at)) = idle_since {
                    if s == sig && at.elapsed() < RECHECK {
                        let waves = e.waves.clone();
                        drop(e);
                        waves.idle();
                        continue;
                    }
                }
                match e.next_wave_job() {
                    Some((track, urgent)) => {
                        idle_since = None;
                        e.run_wave_job(&track, urgent);
                    }
                    None => idle_since = Some((sig, Instant::now())),
                }
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("cannot start the background analysis: {e}");
    }
}

impl Engine {
    /// Changes whenever the worker may find new work: playlist, play
    /// position in it, library refresh, settings.
    fn wave_signature(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let st = self.player.state();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for t in &st.playlist {
            t.id.hash(&mut h);
        }
        st.current.hash(&mut h);
        lock(&self.waves.state).generation.hash(&mut h);
        self.settings().waves.library.hash(&mut h);
        h.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil;

    /// Engine with a config folder and a library of `n` generated songs
    /// (different tempos, so every file has its own content hash).
    fn engine_with_songs(n: usize) -> (Arc<Engine>, Vec<Track>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("music");
        std::fs::create_dir_all(&music).unwrap();
        for i in 0..n {
            let bpm = 100.0 + 10.0 * i as f64;
            testutil::write_wav(&music.join(format!("song{i}.wav")), 22_050, 6.0, bpm);
        }
        let engine = Engine::headless(Some(dir.path().join("config/settings.json")));
        let mut c = engine.lights.config();
        c.lyrics.enabled = false; // no online lookups in tests
        engine.lights.set_config(c);
        let tracks = engine.scan_library(&music);
        assert_eq!(tracks.len(), n);
        (engine, tracks, dir)
    }

    #[test]
    fn analyses_urgent_songs_first_and_caches_them() {
        let (engine, tracks, _dir) = engine_with_songs(3);
        engine
            .player
            .set_playlist(vec![tracks[2].clone(), tracks[0].clone()]);
        // Nothing plays: the first two songs of the playlist are urgent.
        let (first, urgent) = engine.next_wave_job().unwrap();
        assert_eq!((first.id.as_str(), urgent), (tracks[2].id.as_str(), true));
        assert!(engine.run_wave_job(&first, urgent));
        let view = engine.waveform(&first.id, 0).unwrap();
        assert!(view.complete);
        assert_eq!(2 * view.length, view.peak.len());
        assert!(!view.beats.is_empty());
        // Only the new part is sent again.
        let tail = engine.waveform(&first.id, 10).unwrap();
        assert_eq!(tail.peak.len(), 2 * (view.length - 10));
        assert_eq!(tail.from, 10);

        let (second, urgent) = engine.next_wave_job().unwrap();
        assert_eq!((second.id.as_str(), urgent), (tracks[0].id.as_str(), false));
        engine.run_wave_job(&second, urgent);
        // Then the library.
        let (third, urgent) = engine.next_wave_job().unwrap();
        assert_eq!((third.id.as_str(), urgent), (tracks[1].id.as_str(), false));
        engine.set_wave_settings(WaveSettings {
            library: false,
            ..Default::default()
        });
        assert!(engine.next_wave_job().is_none());
    }

    #[test]
    fn beats_of_the_part_decoded_so_far_show_until_the_full_analysis() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("long.wav");
        testutil::write_wav(&path, 22_050, 30.0, 120.0);
        let engine = Engine::headless(Some(dir.path().join("config/settings.json")));
        let mut c = engine.lights.config();
        c.lyrics.enabled = false;
        engine.lights.set_config(c);
        let tracks = engine.scan_library(dir.path());
        let track = tracks[0].clone();
        engine.player.set_playlist(vec![track.clone()]);
        let (stereo, rate) = decode_native(&path, |_, _| true).unwrap();
        let mono: Vec<f32> = stereo
            .chunks(2)
            .map(|f| (f[0] + f[1]) / 2.0)
            .take(rate as usize * 12)
            .collect();
        assert!(engine.partial_analysis(&track, || mono, rate, (0.0, 12.0), false));
        let started = Instant::now();
        while engine.lights.partial(&track.id).is_none() {
            assert!(started.elapsed().as_secs() < 30, "no partial analysis");
            std::thread::sleep(Duration::from_millis(20));
        }
        let (a, _) = engine.lights.partial(&track.id).unwrap();
        assert!((a.bpm - 120.0).abs() < 3.0, "{}", a.bpm);
        assert!(a
            .beats
            .iter()
            .all(|b| *b <= 12.0 - crate::analysis::PARTIAL_TAIL_SECS));
        // The full analysis replaces it, in the display too.
        assert!(engine.run_wave_job(&track, true));
        assert!(engine.lights.partial(&track.id).is_none());
        let view = engine.waveform(&track.id, 0).unwrap();
        assert!(view.complete && view.analysed);
        assert!(view.beats.iter().any(|b| *b > 20.0));
    }

    #[test]
    fn partial_analyses_wait_for_enough_new_audio() {
        assert!(!partial_due(0.0, 5.0));
        assert!(partial_due(0.0, PARTIAL_FIRST_SECS));
        assert!(!partial_due(10.0, 20.0));
        assert!(partial_due(10.0, 10.0 + PARTIAL_STEP_SECS));
    }

    #[test]
    fn urgent_song_interrupts_a_library_song() {
        let (engine, tracks, _dir) = engine_with_songs(2);
        // A library song is analysed while the playlist is empty ...
        let (job, urgent) = engine.next_wave_job().unwrap();
        assert!(!urgent);
        // ... and a song is pulled to the top of the playlist.
        let other = tracks.iter().find(|t| t.id != job.id).unwrap().clone();
        engine.player.set_playlist(vec![other.clone()]);
        assert!(engine.urgent_waiting(&job.id));
        assert!(!engine.run_wave_job(&job, false));
        assert_eq!(engine.next_wave_job().unwrap().0.id, other.id);
    }

    #[test]
    fn song_on_the_headphones_is_analysed_first() {
        let (engine, tracks, _dir) = engine_with_songs(3);
        engine.set_cue_settings(crate::cue::CueSettings {
            device: Some("Headphones".into()),
            volume_db: 0.0,
        });
        let last = tracks.last().unwrap();
        engine.cue_play(&last.id, Some(0.0)).unwrap();
        let (job, urgent) = engine.next_wave_job().unwrap();
        assert_eq!(job.id, last.id);
        assert!(urgent);
        engine.cue_stop();
    }

    #[test]
    fn decks_show_the_playing_and_the_next_song() {
        let (engine, tracks, _dir) = engine_with_songs(2);
        engine.player.set_playlist(tracks.clone());
        let d = engine.wave_decks();
        assert_eq!(d.next.unwrap().track_id, tracks[0].id);
        assert!(d.now.is_none());
    }
}
