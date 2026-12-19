//! Sound-to-light: beats and energy detected live from audio, for songs that
//! are not analysed yet and for music from outside the app (line-in, a band,
//! another DJ). The detector turns what it hears into a short rolling
//! [`Analysis`], so the normal show generator drives the lights.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::analysis::{Analysis, Section, SectionKind};

/// DJ settings for sound-to-light.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SoundSettings {
    /// Songs that are not analysed yet follow beats detected live.
    pub fallback: bool,
    /// Audio input for "lights only" when the app plays nothing: empty = off,
    /// otherwise the input device name ("default" = the system default).
    pub input: String,
}

impl Default for SoundSettings {
    fn default() -> Self {
        Self {
            fallback: true,
            input: String::new(),
        }
    }
}

/// The detector's "now" in the rolling analysis it builds.
pub const NOW: f64 = 30.0;

/// Hops per second of the energy envelope.
const HOPS_PER_SEC: f64 = 100.0;
/// Onsets kept for the tempo estimate (seconds).
const MEMORY_SECS: f64 = 8.0;

/// Live beat and energy detector. Feed it mono samples as they play.
#[derive(Debug, Clone)]
pub struct Detector {
    rate: u32,
    hop: usize,
    /// Samples of the current hop.
    acc: f64,
    acc_n: usize,
    /// Seconds of audio heard so far.
    clock: f64,
    prev_log: f64,
    /// Recent onset-strength values for the adaptive threshold.
    flux: VecDeque<f64>,
    onsets: VecDeque<f64>,
    bpm: Option<f64>,
    /// Time of a beat on the grid (anchored at an onset).
    anchor: f64,
    energy: f64,
    peak: f64,
    since_estimate: f64,
}

impl Detector {
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            hop: (rate as f64 / HOPS_PER_SEC).max(1.0) as usize,
            acc: 0.0,
            acc_n: 0,
            clock: 0.0,
            prev_log: -20.0,
            flux: VecDeque::new(),
            onsets: VecDeque::new(),
            bpm: None,
            anchor: 0.0,
            energy: 0.0,
            peak: 1e-6,
            since_estimate: 0.0,
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Feeds mono samples.
    pub fn push(&mut self, samples: &[f32]) {
        for s in samples {
            self.acc += (*s as f64) * (*s as f64);
            self.acc_n += 1;
            if self.acc_n == self.hop {
                let e = self.acc / self.hop as f64;
                self.acc = 0.0;
                self.acc_n = 0;
                self.hop_done(e);
            }
        }
    }

    fn hop_done(&mut self, e: f64) {
        let dt = 1.0 / HOPS_PER_SEC;
        self.clock += dt;
        // Onset strength: rise of the log energy.
        let log = (e + 1e-9).ln();
        let rise = (log - self.prev_log).max(0.0);
        self.prev_log = log;
        self.flux.push_back(rise);
        if self.flux.len() > 150 {
            self.flux.pop_front();
        }
        let n = self.flux.len() as f64;
        let mean = self.flux.iter().sum::<f64>() / n;
        let var = self.flux.iter().map(|f| (f - mean).powi(2)).sum::<f64>() / n;
        let threshold = mean + 1.5 * var.sqrt() + 0.5;
        let last = self.onsets.back().copied().unwrap_or(f64::MIN);
        if rise > threshold && e > 1e-6 && self.clock - last > 0.2 {
            self.onsets.push_back(self.clock);
        }
        while self
            .onsets
            .front()
            .is_some_and(|t| self.clock - t > MEMORY_SECS)
        {
            self.onsets.pop_front();
        }
        // Energy: RMS smoothed over about two seconds, relative to a
        // slowly decaying peak.
        let rms = e.sqrt();
        self.energy += (rms - self.energy) * (dt / 2.0);
        self.peak = (self.peak * (1.0 - dt / 30.0)).max(self.energy).max(1e-6);
        self.since_estimate += dt;
        if self.since_estimate >= 0.5 {
            self.since_estimate = 0.0;
            self.estimate();
        }
        if self.clock - last > 4.0 && self.onsets.is_empty() {
            self.bpm = None;
        }
    }

    /// Tempo from the intervals between onsets (and their multiples).
    fn estimate(&mut self) {
        let on: Vec<f64> = self.onsets.iter().copied().collect();
        if on.len() < 4 {
            return;
        }
        let mut best = (0.0, 0.0);
        let mut bpm = 70.0;
        while bpm <= 180.0 {
            let period = 60.0 / bpm;
            let mut score = 0.0;
            for i in 0..on.len() {
                for j in i + 1..on.len().min(i + 6) {
                    let beats = (on[j] - on[i]) / period;
                    let off = (beats - beats.round()).abs();
                    if beats.round() >= 1.0 {
                        score += (-(off * off) / 0.005).exp() / beats.round();
                    }
                }
            }
            if score > best.1 + 1e-9 {
                best = (bpm, score);
            }
            bpm += 0.5;
        }
        if best.1 > 0.0 {
            self.bpm = Some(best.0);
            self.anchor = *on.last().unwrap_or(&0.0);
        }
    }

    pub fn bpm(&self) -> Option<f64> {
        self.bpm
    }

    /// Energy 0..1 relative to the loudest part heard recently.
    pub fn energy(&self) -> f32 {
        (self.energy / self.peak).clamp(0.0, 1.0) as f32
    }

    /// A rolling analysis with "now" at [`NOW`]: the detected beat grid, the
    /// current energy and one section whose kind follows the energy.
    pub fn analysis(&self) -> Option<Analysis> {
        let bpm = self.bpm?;
        let period = 60.0 / bpm;
        // Beat grid in local time (now = NOW), from the anchor onset.
        let shift = NOW - self.clock;
        let first = self.anchor + shift - ((self.anchor + shift) / period).floor() * period;
        let beats: Vec<f64> = (0..)
            .map(|k| first + k as f64 * period)
            .take_while(|t| *t < 2.0 * NOW)
            .collect();
        let energy = self.energy();
        let kind = if energy > 0.75 {
            SectionKind::Chorus
        } else if energy > 0.35 {
            SectionKind::Verse
        } else {
            SectionKind::Break
        };
        let steps = (2.0 * NOW / crate::analysis::ENERGY_STEP) as usize;
        Some(Analysis {
            bpm,
            downbeats: beats.iter().step_by(4).copied().collect(),
            beats,
            energy: vec![energy; steps],
            sections: vec![Section {
                start: 0.0,
                end: 2.0 * NOW,
                kind,
                energy,
            }],
            duration: 2.0 * NOW,
            version: 0,
            bpm_start: None,
            tempo_changes: false,
            loudness: None,
            cue_in: 0.0,
            cue_out: None,
            key: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mono click track: a short 880 Hz burst on every beat, at `level`.
    fn clicks(rate: u32, secs: f64, bpm: f64, level: f32) -> Vec<f32> {
        let beat = (60.0 / bpm * rate as f64) as usize;
        (0..(secs * rate as f64) as usize)
            .map(|i| {
                let k = i % beat;
                if k < rate as usize / 50 {
                    let env = 1.0 - k as f32 / (rate as f32 / 50.0);
                    level * env * (i as f32 * std::f32::consts::TAU * 880.0 / rate as f32).sin()
                } else {
                    0.0
                }
            })
            .collect()
    }

    #[test]
    fn finds_the_tempo_and_the_beat() {
        let rate = 44_100;
        let mut d = Detector::new(rate);
        let audio = clicks(rate, 10.0, 120.0, 0.8);
        // Fed in blocks like the light loop does.
        for block in audio.chunks(1102) {
            d.push(block);
        }
        let bpm = d.bpm().expect("tempo");
        assert!((bpm - 120.0).abs() <= 1.0, "{bpm}");
        let a = d.analysis().unwrap();
        // The clicks fall on whole seconds/half seconds: 10 s heard, so now
        // is on a beat (phase near 0 or 1).
        let (_, phase) = a.beat_at(NOW).unwrap();
        assert!(!(0.1..=0.9).contains(&phase), "{phase}");
        assert!(a.energy_at(NOW) > 0.5);
    }

    #[test]
    fn other_tempos_and_silence() {
        let rate = 22_050;
        for want in [90.0, 128.0, 150.0] {
            let mut d = Detector::new(rate);
            d.push(&clicks(rate, 12.0, want, 0.5));
            let bpm = d.bpm().unwrap();
            assert!((bpm - want).abs() <= 1.5, "{want}: {bpm}");
        }
        let mut quiet = Detector::new(rate);
        quiet.push(&vec![0.0; rate as usize * 5]);
        assert!(quiet.bpm().is_none() && quiet.analysis().is_none());
    }

    #[test]
    fn energy_picks_the_section() {
        let rate = 22_050;
        let mut d = Detector::new(rate);
        d.push(&clicks(rate, 8.0, 120.0, 0.9));
        assert_eq!(d.analysis().unwrap().sections[0].kind, SectionKind::Chorus);
        // Much quieter for a while: a calm part.
        d.push(&clicks(rate, 8.0, 120.0, 0.05));
        let a = d.analysis().unwrap();
        assert_eq!(a.sections[0].kind, SectionKind::Break, "{}", d.energy());
    }
}
