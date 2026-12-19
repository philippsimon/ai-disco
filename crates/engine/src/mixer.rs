//! Two-deck mixer with equal-power crossfades. Pure and allocation-free in
//! `render`, so it runs inside the audio callback and is unit-testable.

use std::sync::Arc;

use crate::decode::Pcm;

/// One deck: a loaded track and its play position.
#[derive(Debug, Default, Clone)]
pub struct Deck {
    pub track_id: Option<String>,
    pub pcm: Option<Arc<Pcm>>,
    /// Position in frames.
    pub position: usize,
}

impl Deck {
    fn remaining_frames(&self) -> usize {
        self.pcm
            .as_ref()
            .map(|p| p.frames().saturating_sub(self.position))
            .unwrap_or(0)
    }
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
    pub paused: bool,
    pub master_gain: f32,
}

impl Mixer {
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            decks: [Deck::default(), Deck::default()],
            active: 0,
            fade: None,
            paused: false,
            master_gain: 1.0,
        }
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

    /// Starts a track immediately on the active deck (hard cut).
    pub fn play_now(&mut self, track_id: String, pcm: Arc<Pcm>) {
        self.fade = None;
        let other = 1 - self.active;
        self.decks[other] = Deck::default();
        self.decks[self.active] = Deck {
            track_id: Some(track_id),
            pcm: Some(pcm),
            position: 0,
        };
    }

    /// Loads a track on the idle deck and crossfades to it over `secs`.
    /// `start_secs` skips the track's intro if wanted.
    pub fn crossfade_to(&mut self, track_id: String, pcm: Arc<Pcm>, secs: f64, start_secs: f64) {
        if self.fade.is_some() {
            // A new fade during a fade: the incoming deck becomes the current one.
            self.complete_fade();
        }
        let start = (start_secs * self.rate as f64) as usize;
        let next = 1 - self.active;
        self.decks[next] = Deck {
            track_id: Some(track_id),
            pcm: Some(pcm),
            position: start,
        };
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
        let incoming = self.active;
        let outgoing = 1 - self.active;
        for f in 0..frames {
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
                if let Some(pcm) = &d.pcm {
                    if d.position < pcm.frames() {
                        let i = d.position * 2;
                        out[f * 2] += pcm.samples[i] * gain;
                        out[f * 2 + 1] += pcm.samples[i + 1] * gain;
                        d.position += 1;
                    }
                }
            }
            if let Some(fade) = self.fade {
                if fade.done >= fade.length {
                    self.complete_fade();
                }
            }
        }
        if self.master_gain != 1.0 {
            for s in out.iter_mut() {
                *s *= self.master_gain;
            }
        }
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
