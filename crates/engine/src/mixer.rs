//! Two-deck mixer with equal-power crossfades, per-deck loudness gain and a
//! master limiter. Pure and allocation-free in `render`, so it runs inside
//! the audio callback and is unit-testable.

use std::sync::Arc;

use crate::decode::Pcm;
use crate::loudness::Limiter;

/// Time a deck gain change takes, so corrections never click.
const GAIN_GLIDE_SECS: f32 = 0.5;
/// After a tempo-matched fade the new song returns to its own tempo by this
/// much per second (1 %), too slow to notice.
const SPEED_GLIDE_PER_SEC: f64 = 0.01;

/// One deck: a loaded track and its play position.
#[derive(Debug, Clone)]
pub struct Deck {
    pub track_id: Option<String>,
    pub pcm: Option<Arc<Pcm>>,
    /// Position in frames.
    pub position: usize,
    /// Loudness normalisation gain the deck glides to.
    pub gain: f32,
    /// Gain applied right now.
    applied_gain: f32,
    /// Playback speed (1.0 = original; tempo matching changes it).
    pub speed: f64,
    /// Fraction of a frame between `position` and the next one.
    frac: f64,
    /// Loop from the first to the second frame (a held moment).
    pub loop_frames: Option<(usize, usize)>,
}

impl Default for Deck {
    fn default() -> Self {
        Self {
            track_id: None,
            pcm: None,
            position: 0,
            gain: 1.0,
            applied_gain: 1.0,
            speed: 1.0,
            frac: 0.0,
            loop_frames: None,
        }
    }
}

impl Deck {
    fn new(track_id: String, pcm: Arc<Pcm>, position: usize) -> Self {
        Self {
            track_id: Some(track_id),
            pcm: Some(pcm),
            position,
            ..Self::default()
        }
    }

    fn remaining_frames(&self) -> usize {
        self.pcm
            .as_ref()
            .map(|p| p.frames().saturating_sub(self.position))
            .unwrap_or(0)
    }
}

/// A crossfade that starts when the playing deck reaches `at` (frames),
/// so it can start exactly on a downbeat.
#[derive(Debug)]
struct Pending {
    deck: Deck,
    at: usize,
    length: usize,
}

#[derive(Debug, Clone, Copy)]
struct Fade {
    /// Total length in frames.
    length: usize,
    /// Frames already rendered.
    done: usize,
}

/// The mixer state shared between the control side and the audio callback.
#[derive(Debug)]
pub struct Mixer {
    pub rate: u32,
    decks: [Deck; 2],
    /// Deck that is (or becomes, after a fade) the audible one.
    active: usize,
    fade: Option<Fade>,
    pending: Option<Pending>,
    pub paused: bool,
    pub master_gain: f32,
    /// Karaoke: lead vocals removed from the output (#100).
    pub vocals: crate::vocals::VocalRemover,
    /// Master gain that `master_gain` glides to (volume rules).
    pub master_target: f32,
    /// Ducking for announcements and the microphone (1.0 = none); glides
    /// faster than the master so speech is understood at once.
    pub duck_target: f32,
    duck_gain: f32,
    /// Master peak limiter; None = off.
    pub limiter: Option<Limiter>,
    /// Set recording of the master output; None = off.
    pub recorder: Option<crate::recorder::Recorder>,
}

impl Mixer {
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            decks: [Deck::default(), Deck::default()],
            active: 0,
            fade: None,
            pending: None,
            paused: false,
            master_gain: 1.0,
            vocals: crate::vocals::VocalRemover::new(rate),
            master_target: 1.0,
            duck_target: 1.0,
            duck_gain: 1.0,
            limiter: None,
            recorder: None,
        }
    }

    /// Hands a rendered buffer to the set recording, if one runs.
    pub fn record(&self, buf: &[f32]) {
        if let Some(r) = &self.recorder {
            if !self.paused {
                r.push(buf);
            }
        }
    }

    /// Sets the loudness gain of the deck playing `track_id`. With `glide`
    /// the change is spread over half a second; without it (a deck that is
    /// not audible yet) it applies at once.
    pub fn set_track_gain(&mut self, track_id: &str, gain: f32, glide: bool) {
        for d in &mut self.decks {
            if d.track_id.as_deref() == Some(track_id) {
                d.gain = gain;
                if !glide {
                    d.applied_gain = gain;
                }
            }
        }
    }

    /// Current gain of each loaded deck, as (track id, gain).
    pub fn deck_gains(&self) -> Vec<(String, f32)> {
        self.decks
            .iter()
            .filter_map(|d| d.track_id.clone().map(|id| (id, d.gain)))
            .collect()
    }

    /// Strongest limiter gain reduction in dB since the last call.
    pub fn take_limiter_reduction_db(&mut self) -> f32 {
        self.limiter
            .as_mut()
            .map(|l| l.take_reduction_db())
            .unwrap_or(0.0)
    }

    pub fn active_deck(&self) -> &Deck {
        &self.decks[self.active]
    }

    pub fn is_fading(&self) -> bool {
        self.fade.is_some()
    }

    /// Fade progress 0..1, or None.
    pub fn fade_progress(&self) -> Option<f32> {
        self.fade.map(|f| f.done as f32 / f.length.max(1) as f32)
    }

    /// Audible decks as (track id, position in seconds, gain), for the light show.
    pub fn audible(&self) -> Vec<(String, f64, f32)> {
        let (g_in, g_out) = match self.fade {
            Some(f) => {
                let a =
                    (f.done as f32 / f.length.max(1) as f32).min(1.0) * std::f32::consts::FRAC_PI_2;
                (a.sin(), a.cos())
            }
            None => (1.0, 0.0),
        };
        let mut out = Vec::new();
        for (deck, gain) in [(self.active, g_in), (1 - self.active, g_out)] {
            let d = &self.decks[deck];
            if let (Some(id), true) = (&d.track_id, gain > 0.0) {
                out.push((id.clone(), d.position as f64 / self.rate as f64, gain));
            }
        }
        out
    }

    /// The decoded audio of a loaded track and its play position (frames),
    /// for sound-to-light on songs that are not analysed yet.
    pub fn deck_audio(&self, track_id: &str) -> Option<(Arc<Pcm>, usize)> {
        self.decks
            .iter()
            .find(|d| d.track_id.as_deref() == Some(track_id))
            .and_then(|d| Some((d.pcm.clone()?, d.position)))
    }

    pub fn position_secs(&self) -> f64 {
        self.active_deck().position as f64 / self.rate as f64
    }

    pub fn remaining_secs(&self) -> f64 {
        self.active_deck().remaining_frames() as f64 / self.rate as f64
    }

    /// True when the active deck has played to its end.
    pub fn finished(&self) -> bool {
        let d = self.active_deck();
        d.pcm.is_some() && d.remaining_frames() == 0 && self.fade.is_none()
    }

    /// Loops the playing deck between `range` seconds (None ends the loop).
    pub fn set_loop(&mut self, range: Option<(f64, f64)>) {
        let rate = self.rate as f64;
        let d = &mut self.decks[self.active];
        d.loop_frames = range
            .filter(|(a, b)| b > a)
            .map(|(a, b)| ((a.max(0.0) * rate) as usize, (b * rate) as usize));
    }

    /// True when the playing deck loops.
    pub fn is_looping(&self) -> bool {
        self.active_deck().loop_frames.is_some()
    }

    /// True while a crossfade waits for its start point.
    pub fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Track id of the song waiting for a scheduled crossfade.
    pub fn pending_track(&self) -> Option<&str> {
        self.pending
            .as_ref()
            .and_then(|p| p.deck.track_id.as_deref())
    }

    /// Schedules a crossfade of `secs` that starts when the playing song
    /// reaches `at_secs`, with the new song starting at `start_secs` and
    /// playing at `speed` (tempo matching; it glides back to 1.0 after the
    /// fade). Starts at once if that point has passed.
    pub fn crossfade_at(
        &mut self,
        track_id: String,
        pcm: Arc<Pcm>,
        secs: f64,
        start_secs: f64,
        at_secs: f64,
        speed: f64,
    ) {
        let rate = self.rate as f64;
        let mut deck = Deck::new(track_id, pcm, (start_secs.max(0.0) * rate) as usize);
        deck.speed = speed.clamp(0.5, 2.0);
        let at = (at_secs.max(0.0) * rate) as usize;
        self.pending = Some(Pending {
            deck,
            at,
            length: ((secs * rate) as usize).max(1),
        });
        if self.decks[self.active].pcm.is_none() || self.active_deck().position >= at {
            self.start_pending();
        }
    }

    fn start_pending(&mut self) {
        let Some(p) = self.pending.take() else { return };
        if self.fade.is_some() {
            self.complete_fade();
        }
        let next = 1 - self.active;
        self.decks[next] = p.deck;
        if self.decks[self.active].pcm.is_none() {
            self.decks[self.active] = Deck::default();
            self.active = next;
            return;
        }
        self.active = next;
        self.fade = Some(Fade {
            length: p.length,
            done: 0,
        });
    }

    /// Starts a track immediately on the active deck (hard cut).
    pub fn play_now(&mut self, track_id: String, pcm: Arc<Pcm>) {
        self.fade = None;
        self.pending = None;
        let other = 1 - self.active;
        self.decks[other] = Deck::default();
        self.decks[self.active] = Deck::new(track_id, pcm, 0);
    }

    /// Moves the active deck to `secs` (e.g. past leading silence).
    pub fn seek(&mut self, secs: f64) {
        let rate = self.rate as f64;
        let d = &mut self.decks[self.active];
        if let Some(pcm) = &d.pcm {
            d.position = ((secs.max(0.0) * rate) as usize).min(pcm.frames());
        }
    }

    /// Loads a track on the idle deck and crossfades to it over `secs`.
    /// `start_secs` skips the track's intro if wanted.
    pub fn crossfade_to(&mut self, track_id: String, pcm: Arc<Pcm>, secs: f64, start_secs: f64) {
        self.pending = None;
        if self.fade.is_some() {
            // A new fade during a fade: the incoming deck becomes the current one.
            self.complete_fade();
        }
        let start = (start_secs * self.rate as f64) as usize;
        let next = 1 - self.active;
        self.decks[next] = Deck::new(track_id, pcm, start);
        if self.decks[self.active].pcm.is_none() || secs <= 0.0 {
            self.decks[self.active] = Deck::default();
            self.active = next;
            return;
        }
        self.active = next;
        self.fade = Some(Fade {
            length: ((secs * self.rate as f64) as usize).max(1),
            done: 0,
        });
    }

    fn complete_fade(&mut self) {
        self.fade = None;
        self.decks[1 - self.active] = Deck::default();
    }

    /// Mixes the next `out.len() / 2` stereo frames into `out`.
    pub fn render(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        if self.paused {
            return;
        }
        let frames = out.len() / 2;
        let glide_step = 1.0 / (GAIN_GLIDE_SECS * self.rate.max(1) as f32);
        let speed_step = SPEED_GLIDE_PER_SEC / self.rate.max(1) as f64;
        for f in 0..frames {
            if self
                .pending
                .as_ref()
                .is_some_and(|p| self.decks[self.active].position >= p.at)
            {
                self.start_pending();
            }
            let incoming = self.active;
            let outgoing = 1 - self.active;
            let fading = self.fade.is_some();
            let (g_in, g_out) = match &mut self.fade {
                Some(fade) => {
                    let t = (fade.done as f32 / fade.length as f32).min(1.0);
                    fade.done += 1;
                    // Equal-power curve keeps the perceived loudness constant.
                    let a = t * std::f32::consts::FRAC_PI_2;
                    (a.sin(), a.cos())
                }
                None => (1.0, 0.0),
            };
            for (deck, gain) in [(incoming, g_in), (outgoing, g_out)] {
                // Positions advance even at zero gain so both decks stay in time.
                let d = &mut self.decks[deck];
                if d.applied_gain != d.gain {
                    let diff = d.gain - d.applied_gain;
                    d.applied_gain += diff.clamp(-glide_step, glide_step);
                }
                let gain = gain * d.applied_gain;
                if !fading && d.speed != 1.0 {
                    d.speed += (1.0 - d.speed).clamp(-speed_step, speed_step);
                }
                if let Some(pcm) = &d.pcm {
                    if d.position < pcm.frames() {
                        let i = d.position * 2;
                        let (l, r) = if d.frac == 0.0 || d.position + 1 >= pcm.frames() {
                            (pcm.samples[i], pcm.samples[i + 1])
                        } else {
                            // Linear interpolation between two frames.
                            let t = d.frac as f32;
                            (
                                pcm.samples[i] * (1.0 - t) + pcm.samples[i + 2] * t,
                                pcm.samples[i + 1] * (1.0 - t) + pcm.samples[i + 3] * t,
                            )
                        };
                        out[f * 2] += l * gain;
                        out[f * 2 + 1] += r * gain;
                        if d.speed == 1.0 && d.frac == 0.0 {
                            d.position += 1;
                        } else {
                            let next = d.frac + d.speed;
                            d.position += next.floor() as usize;
                            d.frac = next.fract();
                        }
                        if let Some((from, to)) = d.loop_frames {
                            if d.position >= to && d.position < to + 4 {
                                d.position = from + (d.position - to);
                            }
                        }
                    }
                }
            }
            if let Some(fade) = self.fade {
                if fade.done >= fade.length {
                    self.complete_fade();
                }
            }
        }
        self.vocals.process(out);
        if self.master_gain != self.master_target {
            // Glide over about two seconds per full step, so a quiet-hours
            // rule turns the music down smoothly.
            let step = 1.0 / (2.0 * self.rate.max(1) as f32);
            for frame in out.as_chunks_mut::<2>().0 {
                let diff = self.master_target - self.master_gain;
                self.master_gain += diff.clamp(-step, step);
                frame[0] *= self.master_gain;
                frame[1] *= self.master_gain;
            }
        } else if self.master_gain != 1.0 {
            for s in out.iter_mut() {
                *s *= self.master_gain;
            }
        }
        if self.duck_gain != self.duck_target || self.duck_gain != 1.0 {
            // A full step in 0.4 s.
            let step = 1.0 / (0.4 * self.rate.max(1) as f32);
            for frame in out.as_chunks_mut::<2>().0 {
                let diff = self.duck_target - self.duck_gain;
                self.duck_gain += diff.clamp(-step, step);
                frame[0] *= self.duck_gain;
                frame[1] *= self.duck_gain;
            }
        }
        if let Some(l) = &mut self.limiter {
            l.process(out);
        }
    }

    /// Current ducking gain (1.0 = none).
    pub fn duck_gain(&self) -> f32 {
        self.duck_gain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn constant(level: f32, frames: usize) -> Arc<Pcm> {
        Arc::new(Pcm {
            rate: 100,
            samples: vec![level; frames * 2],
        })
    }

    #[test]
    fn plays_and_finishes() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(0.5, 10));
        let mut out = vec![0.0; 2 * 12];
        m.render(&mut out);
        assert_eq!(out[0], 0.5);
        assert_eq!(out[2 * 9], 0.5);
        assert_eq!(out[2 * 10], 0.0);
        assert!(m.finished());
    }

    #[test]
    fn crossfade_is_equal_power_and_switches_deck() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.crossfade_to("b".into(), constant(1.0, 1000), 1.0, 0.0);
        assert!(m.is_fading());
        let mut out = vec![0.0; 2 * 50];
        m.render(&mut out);
        // Half way: sin(45°) + cos(45°) = 1.414 for two full-level decks.
        let mid = out[2 * 49];
        assert!((mid - (0.5f32.sqrt() * 2.0)).abs() < 0.05, "mid = {mid}");
        let mut out = vec![0.0; 2 * 60];
        m.render(&mut out);
        assert!(!m.is_fading());
        assert_eq!(m.active_deck().track_id.as_deref(), Some("b"));
        assert_eq!(m.active_deck().position, 110);
    }

    #[test]
    fn fade_without_playing_track_starts_directly() {
        let mut m = Mixer::new(100);
        m.crossfade_to("b".into(), constant(1.0, 100), 5.0, 0.0);
        assert!(!m.is_fading());
        assert_eq!(m.active_deck().track_id.as_deref(), Some("b"));
    }

    #[test]
    fn crossfade_can_skip_intro() {
        let mut m = Mixer::new(100);
        m.crossfade_to("b".into(), constant(1.0, 1000), 0.0, 2.0);
        assert_eq!(m.active_deck().position, 200);
    }

    #[test]
    fn deck_gain_glides_to_target() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.set_track_gain("a", 0.5, true);
        let mut out = vec![0.0; 2 * 100];
        m.render(&mut out);
        // A full step of 1.0 takes half a second (50 frames at 100 Hz).
        assert!(out[0] > 0.95);
        assert!((out[2 * 12] - 0.74).abs() < 0.011, "{}", out[2 * 12]);
        assert!((out[2 * 99] - 0.5).abs() < 1e-4);
        m.set_track_gain("a", 0.25, false);
        m.render(&mut out);
        assert!((out[0] - 0.25).abs() < 1e-6);
    }

    #[test]
    fn limiter_caps_the_master() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.set_track_gain("a", 2.0, false);
        m.limiter = Some(Limiter::new(100, -1.0));
        let mut out = vec![0.0; 2 * 50];
        m.render(&mut out);
        let ceiling = crate::loudness::db_to_gain(-1.0);
        let max = out.iter().copied().fold(0f32, f32::max);
        assert!(max <= ceiling + 1e-6, "{max} > {ceiling}");
        assert!(m.take_limiter_reduction_db() > 6.0);
    }

    #[test]
    fn master_glides_to_target() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.master_target = 0.5;
        let mut out = vec![0.0; 2 * 200];
        m.render(&mut out);
        assert!(out[0] > 0.99);
        assert!((out[2 * 199] - 0.5).abs() < 1e-4);
        assert_eq!(m.master_gain, 0.5);
    }

    #[test]
    fn scheduled_fade_starts_at_the_exact_frame() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.crossfade_at("b".into(), constant(1.0, 1000), 1.0, 0.5, 2.0, 1.0);
        assert!(m.has_pending());
        assert_eq!(m.pending_track(), Some("b"));
        let mut out = vec![0.0; 2 * 200];
        m.render(&mut out);
        assert!(!m.is_fading());
        assert_eq!(m.active_deck().position, 200);
        let mut out = vec![0.0; 2];
        m.render(&mut out);
        assert!(m.is_fading(), "fade starts with frame 200");
        assert_eq!(m.active_deck().track_id.as_deref(), Some("b"));
        assert_eq!(m.active_deck().position, 51, "new song from 0.5 s");
    }

    #[test]
    fn faster_deck_glides_back_after_the_fade() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 10_000));
        m.crossfade_at("b".into(), constant(1.0, 10_000), 1.0, 0.0, 0.0, 1.04);
        let mut out = vec![0.0; 2 * 100];
        m.render(&mut out);
        // 100 frames at 1.04 during the fade.
        assert_eq!(m.active_deck().position, 104);
        assert!(!m.is_fading());
        let mut out = vec![0.0; 2 * 500];
        m.render(&mut out);
        assert!((m.active_deck().speed - 1.0).abs() < 1e-9);
    }

    #[test]
    fn ducking_glides_down_and_back() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.duck_target = 0.25;
        let mut out = vec![0.0; 2 * 40];
        m.render(&mut out);
        assert!((out[2 * 39] - 0.25).abs() < 1e-4);
        m.duck_target = 1.0;
        m.render(&mut out);
        assert!((m.duck_gain() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn loop_repeats_a_range_until_released() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.set_loop(Some((1.0, 2.0)));
        assert!(m.is_looping());
        let mut out = vec![0.0; 2 * 350];
        m.render(&mut out);
        // 0..200, then 100..200 once, then 50 more frames.
        assert_eq!(m.active_deck().position, 150);
        m.set_loop(None);
        let mut out = vec![0.0; 2 * 100];
        m.render(&mut out);
        assert_eq!(m.active_deck().position, 250);
    }

    #[test]
    fn pause_outputs_silence() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 100));
        m.paused = true;
        let mut out = vec![1.0; 8];
        m.render(&mut out);
        assert!(out.iter().all(|s| *s == 0.0));
        assert_eq!(m.active_deck().position, 0);
    }
}
