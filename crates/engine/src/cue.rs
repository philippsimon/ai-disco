//! Headphone cue (#83): the DJ listens to any song on a second output
//! device (headphones) while the master mix keeps playing. The cue has its
//! own mixer and output stream; the master is never touched.

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::analysis::{Section, SectionKind};
use crate::engine::{lock, Engine};
use crate::key::KeyInfo;
use crate::library::Track;
use crate::mixer::Mixer;
use crate::output::{self, AudioOutput};

/// Headphone settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CueSettings {
    /// Output device for pre-listening; None = no headphone output.
    pub device: Option<String>,
    /// Headphone level in dB (0 = full).
    pub volume_db: f64,
}

impl CueSettings {
    pub fn clamped(mut self) -> Self {
        self.volume_db = self.volume_db.clamp(-40.0, 0.0);
        self.device = self.device.filter(|d| !d.trim().is_empty());
        self
    }
}

/// What the headphones play.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CueStatus {
    pub track_id: Option<String>,
    pub title: Option<String>,
    pub loading: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub error: Option<String>,
}

/// What the library's pre-listen player shows of a song (#203): tempo, key
/// and its parts to jump to.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CueParts {
    pub bpm: Option<f64>,
    pub key: Option<KeyInfo>,
    pub sections: Vec<Section>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum CueError {
    #[error("Choose a headphone output in Settings > Sound first.")]
    NoDevice,
    #[error("Song not found.")]
    UnknownTrack,
    #[error("Headphone output: {0}")]
    Output(String),
}

#[derive(Default)]
struct Inner {
    /// Running stream and the device it plays on.
    output: Option<(String, AudioOutput)>,
    track: Option<Track>,
    loading: bool,
    error: Option<String>,
    /// Bumped by every play/stop so a slow decode does not start late.
    generation: u64,
}

/// The second player for the headphones.
pub struct CuePlayer {
    mixer: Arc<Mutex<Mixer>>,
    inner: Mutex<Inner>,
    /// False in tests and headless use: nothing is opened.
    audio: bool,
}

impl CuePlayer {
    pub fn new(rate: u32, audio: bool) -> Self {
        Self {
            mixer: Arc::new(Mutex::new(Mixer::new(rate))),
            inner: Mutex::new(Inner::default()),
            audio,
        }
    }

    /// Plays `track` on `settings.device` from `from` seconds.
    pub fn play(
        self: &Arc<Self>,
        track: Track,
        from: f64,
        settings: &CueSettings,
    ) -> Result<(), CueError> {
        let device = settings.device.clone().ok_or(CueError::NoDevice)?;
        let mut inner = lock(&self.inner);
        if self.audio && inner.output.as_ref().map(|(d, _)| d) != Some(&device) {
            inner.output = None;
            let out = output::start_on(self.mixer.clone(), Some(device.clone()))
                .map_err(|e| CueError::Output(e.to_string()))?;
            inner.output = Some((device, out));
        }
        inner.generation += 1;
        let generation = inner.generation;
        inner.track = Some(track.clone());
        inner.loading = true;
        inner.error = None;
        drop(inner);
        {
            let mut m = lock(&self.mixer);
            m.stop();
            m.master_target = crate::loudness::db_to_gain(settings.volume_db);
            m.master_gain = m.master_target;
            m.paused = false;
        }
        let me = self.clone();
        let rate = lock(&self.mixer).rate;
        std::thread::Builder::new()
            .name("cue-decode".into())
            .spawn(move || {
                let decoded = crate::decode::decode_file(&track.path, rate);
                let mut inner = lock(&me.inner);
                if inner.generation != generation {
                    return;
                }
                inner.loading = false;
                match decoded {
                    Ok(pcm) => {
                        let mut m = lock(&me.mixer);
                        m.play_now(track.id.clone(), Arc::new(pcm));
                        m.seek(from);
                    }
                    Err(e) => inner.error = Some(e.to_string()),
                }
            })
            .map_err(|e| CueError::Output(e.to_string()))?;
        Ok(())
    }

    /// Plays an already decoded deck on the headphones from `from` seconds
    /// the way the deck sounds (#240, #310); [`CuePlayer::follow_step`]
    /// keeps it in time.
    pub fn follow(
        &self,
        track: Track,
        pcm: Arc<crate::decode::Pcm>,
        from: f64,
        sound: &DeckSound,
        settings: &CueSettings,
    ) -> Result<(), CueError> {
        let device = settings.device.clone().ok_or(CueError::NoDevice)?;
        let mut inner = lock(&self.inner);
        if self.audio && inner.output.as_ref().map(|(d, _)| d) != Some(&device) {
            inner.output = None;
            let out = output::start_on(self.mixer.clone(), Some(device.clone()))
                .map_err(|e| CueError::Output(e.to_string()))?;
            inner.output = Some((device, out));
        }
        inner.generation += 1;
        inner.track = Some(track.clone());
        inner.loading = false;
        inner.error = None;
        let mut m = lock(&self.mixer);
        m.stop();
        m.master_target = crate::loudness::db_to_gain(settings.volume_db);
        m.master_gain = m.master_target;
        m.paused = false;
        m.play_now(track.id.clone(), pcm);
        m.seek(from);
        sound.apply(&mut m, &track.id);
        Ok(())
    }

    /// Keeps the followed deck in time and sounding like the deck: same
    /// tempo, gain, EQ, filter and stems, paused with it, and moved when it
    /// is more than 40 ms off.
    pub fn follow_step(&self, track_id: &str, position: f64, sound: &DeckSound, paused: bool) {
        let mut m = lock(&self.mixer);
        if m.active_deck().track_id.as_deref() != Some(track_id) {
            return;
        }
        m.paused = paused;
        sound.apply(&mut m, track_id);
        if (m.position_secs() - position).abs() > 0.04 {
            m.seek(position);
        }
    }

    /// Stops the headphones and releases the device (kept while the
    /// master plays on the headphones).
    pub fn stop(&self) {
        let mut inner = lock(&self.inner);
        inner.generation += 1;
        inner.track = None;
        inner.loading = false;
        let mut m = lock(&self.mixer);
        m.stop();
        if !m.tap_in.as_ref().is_some_and(|t| t.is_on()) {
            inner.output = None;
        }
    }

    /// The master copy the headphones can play (#242).
    pub fn set_master_tap(&self, tap: Arc<crate::mixer::MasterTap>) {
        lock(&self.mixer).tap_in = Some(tap);
    }

    /// True while the master plays on the headphones.
    pub fn master_on(&self) -> bool {
        lock(&self.mixer).tap_in.as_ref().is_some_and(|t| t.is_on())
    }

    /// The MASTER button (#242): the master mix on the headphones, under
    /// the cued deck.
    pub fn listen_master(&self, on: bool, settings: &CueSettings) -> Result<(), CueError> {
        let mut inner = lock(&self.inner);
        if on {
            let device = settings.device.clone().ok_or(CueError::NoDevice)?;
            if self.audio && inner.output.as_ref().map(|(d, _)| d) != Some(&device) {
                inner.output = None;
                let out = output::start_on(self.mixer.clone(), Some(device.clone()))
                    .map_err(|e| CueError::Output(e.to_string()))?;
                inner.output = Some((device, out));
            }
        }
        let mut m = lock(&self.mixer);
        if let Some(t) = &m.tap_in {
            t.set_on(on);
        }
        if on {
            m.master_target = crate::loudness::db_to_gain(settings.volume_db);
            m.master_gain = m.master_target;
        } else if inner.track.is_none() {
            inner.output = None;
        }
        Ok(())
    }

    pub fn seek(&self, secs: f64) {
        lock(&self.mixer).seek(secs);
    }

    /// Applies a new level at once.
    pub fn set_volume(&self, db: f64) {
        let mut m = lock(&self.mixer);
        m.master_target = crate::loudness::db_to_gain(db);
        m.master_gain = m.master_target;
    }

    /// The song on the headphones (also while it loads).
    pub(crate) fn track(&self) -> Option<Track> {
        lock(&self.inner).track.clone()
    }

    pub fn status(&self) -> CueStatus {
        let inner = lock(&self.inner);
        let m = lock(&self.mixer);
        let deck = m.active_deck();
        let playing = inner
            .track
            .as_ref()
            .is_some_and(|t| deck.track_id.as_deref() == Some(t.id.as_str()));
        CueStatus {
            track_id: inner.track.as_ref().map(|t| t.id.clone()),
            title: inner.track.as_ref().map(|t| t.title.clone()),
            loading: inner.loading,
            position_secs: if playing { m.position_secs() } else { 0.0 },
            duration_secs: if playing {
                deck.pcm.as_ref().map(|p| p.duration_secs()).unwrap_or(0.0)
            } else {
                0.0
            },
            error: inner.error.clone(),
        }
    }

    #[cfg(test)]
    pub(crate) fn mixer(&self) -> &Arc<Mutex<Mixer>> {
        &self.mixer
    }
}

/// How a deck sounds, for the headphones that follow it (#310): its
/// tempo (as `rate`), gain, EQ, filter and stems, independent of the
/// crossfader. The channel fader is left out (pre-fader listening).
#[derive(Clone)]
pub struct DeckSound {
    pub control: crate::mixer::DeckControl,
    pub three_band: bool,
    pub stems: Option<Arc<crate::stems::StemPcm>>,
}

impl DeckSound {
    /// The sound of the deck playing `track_id` at `rate` on `mix`.
    pub fn of(mix: &Mixer, track_id: &str, rate: f64) -> Self {
        let mut control = mix.controls(track_id);
        control.tempo = rate;
        control.strip.volume = 1.0;
        Self {
            control,
            three_band: mix.three_band(),
            stems: mix.deck_stems(track_id),
        }
    }

    fn apply(&self, m: &mut Mixer, track_id: &str) {
        if m.three_band() != self.three_band {
            m.set_three_band(self.three_band);
        }
        if let Some(st) = &self.stems {
            if !m.has_stems(track_id) {
                m.attach_stems(track_id, st);
            }
        }
        if m.controls(track_id) != self.control {
            m.set_controls(track_id, self.control);
        }
    }
}

impl Engine {
    /// Output devices to choose the headphones from.
    pub fn cue_devices(&self) -> Vec<String> {
        output::output_devices()
    }

    pub fn cue_settings(&self) -> CueSettings {
        self.settings().cue
    }

    pub fn set_cue_settings(&self, s: CueSettings) {
        let s = s.clamped();
        if s.device != self.settings().cue.device {
            self.cue.stop();
        }
        self.cue.set_volume(s.volume_db);
        self.update_settings(|x| x.cue = s);
    }

    /// Pre-listens to a song: from `from` seconds, or else from its first
    /// chorus (the part that tells most about a song), or its cue-in point.
    pub fn cue_play(self: &Arc<Self>, track_id: &str, from: Option<f64>) -> Result<(), CueError> {
        let track = self.cue_track(track_id).ok_or(CueError::UnknownTrack)?;
        let from = from.unwrap_or_else(|| {
            self.lights
                .cached_analysis(&track)
                .map(|a| {
                    a.sections
                        .iter()
                        .find(|s| s.kind == SectionKind::Chorus)
                        .map(|s| s.start)
                        .unwrap_or(a.cue_in)
                })
                .unwrap_or(0.0)
        });
        self.cue.play(track, from, &self.settings().cue)?;
        // The song on the headphones is analysed next, so its waveform and
        // parts show up while the DJ listens (analyzer.rs).
        self.waves.poke();
        Ok(())
    }

    /// A library or playlist song by id.
    fn cue_track(&self, track_id: &str) -> Option<Track> {
        self.tracks_by_id(&[track_id.to_string()])
            .pop()
            .or_else(|| {
                self.player
                    .state()
                    .playlist
                    .into_iter()
                    .find(|t| t.id == track_id)
            })
    }

    /// Tempo, key and parts of a song; None until it is analysed.
    pub fn cue_parts(&self, track_id: &str) -> Option<CueParts> {
        let track = self.cue_track(track_id)?;
        let a = self.lights.cached_analysis(&track)?;
        Some(CueParts {
            bpm: a.display_bpm(),
            key: a.key.map(KeyInfo::from),
            sections: a.sections.clone(),
        })
    }

    pub fn cue_stop(&self) {
        self.cue.stop();
    }

    pub fn cue_seek(&self, secs: f64) {
        self.cue.seek(secs);
    }

    pub fn cue_status(&self) -> CueStatus {
        self.cue.status()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn headphones_take_the_decks_stems_and_knobs() {
        let pcm = Arc::new(crate::decode::Pcm {
            rate: 100,
            samples: vec![0.5; 2_000],
        });
        let mut deck = Mixer::new(100);
        deck.play_now("a".into(), pcm.clone());
        deck.attach_stems(
            "a",
            &Arc::new(crate::stems::StemPcm {
                vocals: vec![0.1; 2_000],
                drums: vec![0.1; 2_000],
                bass: vec![0.1; 2_000],
            }),
        );
        deck.set_three_band(true);
        let mut c = deck.controls("a");
        c.stems = [false, true, true, true];
        c.strip.volume = 0.0;
        c.strip.eq_db = [0.0, -6.0, 0.0];
        deck.set_controls("a", c);
        let sound = DeckSound::of(&deck, "a", 1.04);

        let mut phones = Mixer::new(100);
        phones.play_now("a".into(), pcm);
        sound.apply(&mut phones, "a");
        assert!(phones.has_stems("a") && phones.three_band());
        let p = phones.controls("a");
        assert_eq!(p.stems, [false, true, true, true]);
        assert_eq!(p.strip.eq_db, [0.0, -6.0, 0.0]);
        assert_eq!(p.strip.volume, 1.0, "the channel fader stays out");
        assert!((p.tempo - 1.04).abs() < 1e-9);
    }

    fn wav(dir: &std::path::Path) -> Track {
        let path = dir.join("tone.wav");
        write_tone(&path, 3.0);
        Track {
            id: "tone".into(),
            path,
            title: "Tone".into(),
            artist: None,
            album: None,
            genre: None,
            year: None,
            duration_secs: 3.0,
        }
    }

    /// 16-bit stereo 44.1 kHz WAV with a quiet 440 Hz tone.
    fn write_tone(path: &std::path::Path, secs: f64) {
        let rate = 44_100u32;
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
            let t = i as f64 / rate as f64;
            let v = ((2.0 * std::f64::consts::PI * 440.0 * t).sin() * 3000.0) as i16;
            b.extend_from_slice(&v.to_le_bytes());
            b.extend_from_slice(&v.to_le_bytes());
        }
        std::fs::write(path, b).unwrap();
    }

    fn wait(cue: &CuePlayer) -> CueStatus {
        let start = Instant::now();
        loop {
            let s = cue.status();
            if !s.loading || start.elapsed() > Duration::from_secs(10) {
                return s;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn needs_a_device() {
        let cue = Arc::new(CuePlayer::new(44_100, false));
        let dir = tempfile::tempdir().unwrap();
        let err = cue.play(wav(dir.path()), 0.0, &CueSettings::default());
        assert_eq!(err, Err(CueError::NoDevice));
    }

    #[test]
    fn plays_from_the_given_position_and_stops() {
        let cue = Arc::new(CuePlayer::new(44_100, false));
        let dir = tempfile::tempdir().unwrap();
        let settings = CueSettings {
            device: Some("Headphones".into()),
            volume_db: -6.0,
        };
        cue.play(wav(dir.path()), 1.5, &settings).unwrap();
        let s = wait(&cue);
        assert_eq!(s.track_id.as_deref(), Some("tone"));
        assert!((s.position_secs - 1.5).abs() < 0.01, "{}", s.position_secs);
        assert!((s.duration_secs - 3.0).abs() < 0.01);
        assert!((cue.mixer().lock().unwrap().master_gain - 0.501).abs() < 0.01);
        cue.seek(0.5);
        assert!((cue.status().position_secs - 0.5).abs() < 0.01);
        cue.stop();
        let s = cue.status();
        assert_eq!(s.track_id, None);
        assert_eq!(s.duration_secs, 0.0);
    }

    #[test]
    fn engine_cues_a_library_song_and_keeps_the_master() {
        let dir = tempfile::tempdir().unwrap();
        let e = Engine::headless(Some(dir.path().join("settings.json")));
        e.set_library_for_tests(vec![wav(dir.path())]);
        assert_eq!(e.cue_play("tone", None), Err(CueError::NoDevice));
        e.set_cue_settings(CueSettings {
            device: Some("Headphones".into()),
            volume_db: 3.0,
        });
        assert_eq!(e.cue_settings().volume_db, 0.0, "clamped");
        assert_eq!(e.cue_play("nope", None), Err(CueError::UnknownTrack));
        e.cue_play("tone", Some(1.0)).unwrap();
        let s = wait(&e.cue);
        assert_eq!(s.title.as_deref(), Some("Tone"));
        assert_eq!(e.player.state().current, None, "master untouched");
        assert_eq!(e.cue.track().map(|t| t.id).as_deref(), Some("tone"));
        e.cue_stop();
    }

    #[test]
    fn parts_wait_for_the_analysis() {
        let dir = tempfile::tempdir().unwrap();
        let e = Engine::headless(Some(dir.path().join("settings.json")));
        e.set_library_for_tests(vec![wav(dir.path())]);
        assert_eq!(e.cue_parts("nope"), None);
        assert_eq!(e.cue_parts("tone"), None, "not analysed yet");
    }
}
