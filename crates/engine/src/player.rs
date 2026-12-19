//! Playlist player: decides what plays when, decodes in the background and
//! drives the mixer (auto-mix at the end of a track, fade to any song).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;

use crate::decode::{decode_file, Pcm};
use crate::error::{Error, Result};
use crate::library::Track;
use crate::mixer::Mixer;

/// How to switch to another song.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Transition {
    /// Hard cut.
    Cut,
    /// Crossfade using the configured crossfade length.
    Fade,
}

/// A song that is still to come, with its estimated start.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Upcoming {
    pub index: usize,
    pub starts_in_secs: f64,
}

/// Snapshot for the desktop UI and the phone remote.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub playlist: Vec<Track>,
    pub current: Option<usize>,
    pub paused: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub crossfade_secs: f64,
    pub fading: bool,
    /// Playlist index that is being decoded for a requested switch.
    pub loading: Option<usize>,
    pub upcoming: Vec<Upcoming>,
    pub error: Option<String>,
}

const CACHE_SIZE: usize = 4;

/// Turns a track into PCM at the given sample rate.
type Decoder = dyn Fn(&Track, u32) -> Result<Pcm> + Send + Sync;
/// Called after a track was decoded (e.g. to analyse it).
pub type OnLoaded = Arc<dyn Fn(&Track, Arc<Pcm>) + Send + Sync>;
/// Loudness normalisation gain for a track id (1.0 = unchanged).
pub type GainSource = Arc<dyn Fn(&str) -> f32 + Send + Sync>;

#[derive(Debug)]
struct Inner {
    playlist: Vec<Track>,
    current: Option<usize>,
    crossfade_secs: f64,
    loading: Option<usize>,
    /// Bumped by every user switch, so stale background decodes are ignored.
    generation: u64,
    cache: HashMap<String, Arc<Pcm>>,
    cache_order: Vec<String>,
    preloading: Option<String>,
    error: Option<String>,
}

/// Thread-safe player handle; clone freely.
#[derive(Clone)]
pub struct Player {
    mixer: Arc<Mutex<Mixer>>,
    inner: Arc<Mutex<Inner>>,
    decoder: Arc<Decoder>,
    on_loaded: Arc<Mutex<Option<OnLoaded>>>,
    gain_source: Arc<Mutex<Option<GainSource>>>,
}

impl Player {
    pub fn new(mixer: Arc<Mutex<Mixer>>) -> Self {
        Self::with_decoder(mixer, |t, rate| decode_file(&t.path, rate))
    }

    /// Player with a custom decoder (tests).
    pub fn with_decoder(
        mixer: Arc<Mutex<Mixer>>,
        decoder: impl Fn(&Track, u32) -> Result<Pcm> + Send + Sync + 'static,
    ) -> Self {
        Self {
            mixer,
            inner: Arc::new(Mutex::new(Inner {
                playlist: Vec::new(),
                current: None,
                crossfade_secs: 8.0,
                loading: None,
                generation: 0,
                cache: HashMap::new(),
                cache_order: Vec::new(),
                preloading: None,
                error: None,
            })),
            decoder: Arc::new(decoder),
            on_loaded: Arc::new(Mutex::new(None)),
            gain_source: Arc::new(Mutex::new(None)),
        }
    }

    /// Sets where loudness normalisation gains come from.
    pub fn set_gain_source(&self, f: GainSource) {
        *self.gain_source.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }

    fn gain_for(&self, track_id: &str) -> f32 {
        let source = self
            .gain_source
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        source.map(|f| f(track_id)).unwrap_or(1.0)
    }

    /// Brings every loaded deck to its current normalisation gain (e.g.
    /// after the analysis finished or the target level changed).
    fn update_gains(&self) {
        let decks = self.mix().deck_gains();
        for (id, current) in decks {
            let gain = self.gain_for(&id);
            if (gain - current).abs() > 1e-3 {
                self.mix().set_track_gain(&id, gain, true);
            }
        }
    }

    /// Sets the hook that runs after every newly decoded track.
    pub fn set_on_loaded(&self, f: OnLoaded) {
        *self.on_loaded.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }

    pub fn mixer(&self) -> &Arc<Mutex<Mixer>> {
        &self.mixer
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn mix(&self) -> MutexGuard<'_, Mixer> {
        self.mixer.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Replaces the playlist. The playing song keeps playing if it is in the
    /// new list.
    pub fn set_playlist(&self, tracks: Vec<Track>) {
        let playing = self.mix().active_deck().track_id.clone();
        let mut inner = self.inner();
        inner.current = playing
            .as_ref()
            .and_then(|id| tracks.iter().position(|t| &t.id == id));
        inner.playlist = tracks;
        inner.loading = None;
        inner.generation += 1;
    }

    /// Inserts `tracks` at playlist index `at` (clamped to the end) without
    /// interrupting playback or a running switch. Songs that are already
    /// later in the playlist are moved instead of duplicated; the playing
    /// song is never moved. Returns the index of the first inserted song.
    pub fn insert(&self, at: usize, tracks: Vec<Track>) -> usize {
        let mut inner = self.inner();
        let cur = inner.current;
        let loading_id = inner
            .loading
            .and_then(|i| inner.playlist.get(i))
            .map(|t| t.id.clone());
        let playing_id = cur
            .and_then(|c| inner.playlist.get(c))
            .map(|t| t.id.clone());
        let tracks: Vec<Track> = tracks
            .into_iter()
            .filter(|t| Some(&t.id) != playing_id.as_ref())
            .collect();
        let first_movable = cur.map(|c| c + 1).unwrap_or(0);
        let mut at = at.min(inner.playlist.len());
        let mut i = first_movable;
        while i < inner.playlist.len() {
            if tracks.iter().any(|t| t.id == inner.playlist[i].id) {
                inner.playlist.remove(i);
                if i < at {
                    at -= 1;
                }
            } else {
                i += 1;
            }
        }
        let at = at.max(first_movable.min(inner.playlist.len()));
        for (k, t) in tracks.into_iter().enumerate() {
            inner.playlist.insert(at + k, t);
        }
        if let Some(id) = loading_id {
            inner.loading = inner.playlist.iter().position(|t| t.id == id);
        }
        at
    }

    pub fn set_crossfade(&self, secs: f64) {
        self.inner().crossfade_secs = secs.clamp(0.0, 30.0);
    }

    pub fn set_paused(&self, paused: bool) {
        self.mix().paused = paused;
    }

    /// Switches to playlist entry `index`. Decoding runs in the background;
    /// the switch happens as soon as the song is ready.
    pub fn switch_to(&self, index: usize, transition: Transition) -> Result<()> {
        let (track, generation) = {
            let mut inner = self.inner();
            let track = inner
                .playlist
                .get(index)
                .cloned()
                .ok_or(Error::NoTrack(index))?;
            inner.generation += 1;
            inner.loading = Some(index);
            (track, inner.generation)
        };
        let me = self.clone();
        std::thread::spawn(move || {
            let pcm = me.load(&track);
            let mut inner = me.inner();
            if inner.generation != generation {
                return;
            }
            inner.loading = None;
            match pcm {
                Ok(pcm) => {
                    inner.error = None;
                    inner.current = Some(index);
                    let secs = inner.crossfade_secs;
                    drop(inner);
                    let gain = me.gain_for(&track.id);
                    let mut mix = me.mix();
                    mix.paused = false;
                    match transition {
                        Transition::Cut => mix.play_now(track.id.clone(), pcm),
                        Transition::Fade => mix.crossfade_to(track.id.clone(), pcm, secs, 0.0),
                    }
                    mix.set_track_gain(&track.id, gain, false);
                }
                Err(e) => inner.error = Some(e.to_string()),
            }
        });
        Ok(())
    }

    /// Fades to the next song in the playlist.
    pub fn next(&self, transition: Transition) -> Result<()> {
        let next = self.inner().current.map(|c| c + 1).unwrap_or(0);
        self.switch_to(next, transition)
    }

    /// Decodes a track or takes it from the cache.
    fn load(&self, track: &Track) -> Result<Arc<Pcm>> {
        if let Some(p) = self.inner().cache.get(&track.id) {
            return Ok(p.clone());
        }
        let rate = self.mix().rate;
        let pcm = Arc::new((self.decoder)(track, rate)?);
        let hook = self
            .on_loaded
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(f) = hook {
            f(track, pcm.clone());
        }
        let mut inner = self.inner();
        inner.cache.insert(track.id.clone(), pcm.clone());
        inner.cache_order.push(track.id.clone());
        while inner.cache_order.len() > CACHE_SIZE {
            let old = inner.cache_order.remove(0);
            inner.cache.remove(&old);
        }
        Ok(pcm)
    }

    /// Called about ten times a second: preloads the next song and starts
    /// the automatic crossfade before the current song ends.
    pub fn tick(&self) {
        self.update_gains();
        let (remaining, fading, finished, playing_id) = {
            let m = self.mix();
            (
                m.remaining_secs(),
                m.is_fading(),
                m.finished(),
                m.active_deck().track_id.clone(),
            )
        };
        let mut inner = self.inner();
        let Some(cur) = inner.current else { return };
        if inner.loading.is_some() || fading || playing_id.is_none() {
            return;
        }
        let Some(next) = inner.playlist.get(cur + 1).cloned() else {
            return;
        };
        let cached = inner.cache.get(&next.id).cloned();
        match cached {
            None => {
                if inner.preloading.as_ref() != Some(&next.id) {
                    inner.preloading = Some(next.id.clone());
                    let me = self.clone();
                    std::thread::spawn(move || {
                        let r = me.load(&next);
                        let mut inner = me.inner();
                        inner.preloading = None;
                        if let Err(e) = r {
                            inner.error = Some(e.to_string());
                        }
                    });
                }
            }
            Some(pcm) => {
                let secs = inner.crossfade_secs;
                if finished || remaining <= secs {
                    inner.current = Some(cur + 1);
                    inner.generation += 1;
                    drop(inner);
                    let gain = self.gain_for(&next.id);
                    let mut mix = self.mix();
                    mix.crossfade_to(next.id.clone(), pcm, remaining.min(secs), 0.0);
                    mix.set_track_gain(&next.id, gain, false);
                }
            }
        }
    }

    pub fn state(&self) -> PlayerState {
        let (position, duration, paused, fading) = {
            let m = self.mix();
            let d = m.active_deck();
            let duration = d.pcm.as_ref().map(|p| p.duration_secs()).unwrap_or(0.0);
            (m.position_secs(), duration, m.paused, m.is_fading())
        };
        let inner = self.inner();
        let mut upcoming = Vec::new();
        if let Some(cur) = inner.current {
            let xf = inner.crossfade_secs;
            let mut t = (duration - position - xf).max(0.0);
            for (i, track) in inner.playlist.iter().enumerate().skip(cur + 1) {
                upcoming.push(Upcoming {
                    index: i,
                    starts_in_secs: t,
                });
                t += (track.duration_secs - xf).max(0.0);
            }
        }
        PlayerState {
            playlist: inner.playlist.clone(),
            current: inner.current,
            paused,
            position_secs: position,
            duration_secs: duration,
            crossfade_secs: inner.crossfade_secs,
            fading,
            loading: inner.loading,
            upcoming,
            error: inner.error.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    const RATE: u32 = 100;

    fn track(id: &str, secs: f64) -> Track {
        Track {
            id: id.into(),
            path: PathBuf::from(format!("{id}.wav")),
            title: id.to_uppercase(),
            artist: None,
            album: None,
            genre: None,
            year: None,
            duration_secs: secs,
        }
    }

    fn player() -> Player {
        let mixer = Arc::new(Mutex::new(Mixer::new(RATE)));
        Player::with_decoder(mixer, |t, rate| {
            Ok(Pcm {
                rate,
                samples: vec![0.5; (t.duration_secs * rate as f64) as usize * 2],
            })
        })
    }

    fn wait_until(p: &Player, cond: impl Fn(&PlayerState) -> bool) -> PlayerState {
        let start = Instant::now();
        loop {
            let s = p.state();
            if cond(&s) {
                return s;
            }
            assert!(start.elapsed() < Duration::from_secs(5), "timeout: {s:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn render_secs(p: &Player, secs: f64) {
        let mut buf = vec![0.0; 2 * (RATE as f64 * secs) as usize];
        p.mixer().lock().unwrap().render(&mut buf);
    }

    #[test]
    fn switch_to_plays_requested_song() {
        let p = player();
        p.set_playlist(vec![track("a", 30.0), track("b", 30.0)]);
        p.switch_to(1, Transition::Cut).unwrap();
        let s = wait_until(&p, |s| s.current == Some(1));
        assert_eq!(s.loading, None);
        assert!((s.duration_secs - 30.0).abs() < 0.01);
    }

    #[test]
    fn unknown_index_is_an_error() {
        let p = player();
        assert!(matches!(
            p.switch_to(3, Transition::Cut),
            Err(Error::NoTrack(3))
        ));
    }

    #[test]
    fn automix_crossfades_into_next_song() {
        let p = player();
        p.set_crossfade(5.0);
        p.set_playlist(vec![track("a", 20.0), track("b", 20.0)]);
        p.switch_to(0, Transition::Cut).unwrap();
        wait_until(&p, |s| s.current == Some(0));
        p.tick(); // starts preloading "b"
        wait_until(&p, |_| p.inner().cache.contains_key("b"));
        render_secs(&p, 14.0);
        p.tick();
        assert_eq!(p.state().current, Some(0), "too early to fade");
        render_secs(&p, 1.5);
        p.tick();
        let s = p.state();
        assert_eq!(s.current, Some(1));
        assert!(s.fading);
    }

    #[test]
    fn songs_play_at_their_normalisation_gain() {
        let p = player();
        p.set_gain_source(Arc::new(|id| if id == "a" { 0.5 } else { 1.0 }));
        p.set_playlist(vec![track("a", 30.0), track("b", 30.0)]);
        p.switch_to(0, Transition::Cut).unwrap();
        wait_until(&p, |s| s.current == Some(0));
        let mut buf = vec![0.0; 4];
        p.mixer().lock().unwrap().render(&mut buf);
        assert!((buf[0] - 0.25).abs() < 1e-6, "{}", buf[0]);
        // A changed gain (e.g. new target level) glides in on the next tick.
        p.set_gain_source(Arc::new(|_| 1.0));
        p.tick();
        assert_eq!(p.mixer().lock().unwrap().deck_gains()[0].1, 1.0);
    }

    #[test]
    fn upcoming_start_times_account_for_crossfades() {
        let p = player();
        p.set_crossfade(10.0);
        p.set_playlist(vec![track("a", 100.0), track("b", 60.0), track("c", 60.0)]);
        p.switch_to(0, Transition::Cut).unwrap();
        wait_until(&p, |s| s.current == Some(0));
        render_secs(&p, 30.0);
        let s = p.state();
        assert_eq!(s.upcoming.len(), 2);
        assert!((s.upcoming[0].starts_in_secs - 60.0).abs() < 0.1);
        assert!((s.upcoming[1].starts_in_secs - 110.0).abs() < 0.1);
    }

    #[test]
    fn new_playlist_keeps_playing_song() {
        let p = player();
        p.set_playlist(vec![track("a", 30.0), track("b", 30.0)]);
        p.switch_to(1, Transition::Cut).unwrap();
        wait_until(&p, |s| s.current == Some(1));
        p.set_playlist(vec![track("c", 30.0), track("b", 30.0), track("a", 30.0)]);
        assert_eq!(p.state().current, Some(1));
    }

    #[test]
    fn insert_moves_upcoming_and_keeps_playing_song() {
        let p = player();
        p.set_playlist(
            ["a", "b", "c", "d"]
                .iter()
                .map(|i| track(i, 10.0))
                .collect(),
        );
        p.switch_to(1, Transition::Cut).unwrap();
        wait_until(&p, |s| s.current == Some(1));
        let ids = |p: &Player| {
            p.state()
                .playlist
                .iter()
                .map(|t| t.id.clone())
                .collect::<Vec<_>>()
        };
        // "d" is upcoming: moved, not duplicated; "b" plays: not inserted.
        let at = p.insert(3, vec![track("x", 5.0), track("d", 10.0), track("b", 10.0)]);
        assert_eq!(at, 3);
        assert_eq!(ids(&p), ["a", "b", "c", "x", "d"]);
        assert_eq!(p.state().current, Some(1));
        // Positions before the next song are pushed behind the playing one.
        let at = p.insert(0, vec![track("y", 5.0)]);
        assert_eq!(at, 2);
        assert_eq!(ids(&p), ["a", "b", "y", "c", "x", "d"]);
        // Past the end appends.
        assert_eq!(p.insert(99, vec![track("z", 5.0)]), 6);
    }
}
