//! Track analysis: tempo, beat grid, downbeats, energy curve and sections.
//! Deterministic (same PCM, same result) so results can be cached (AGENTS.md).

use std::path::{Path, PathBuf};

use rustfft::num_complex::Complex;
use rustfft::FftPlanner;
use serde::{Deserialize, Serialize};

use crate::decode::Pcm;

/// Bump when the algorithm changes, so cached results are recomputed.
pub const ANALYSIS_VERSION: u32 = 6;

const FRAME: usize = 1024;
const HOP: usize = 512;
/// Energy curve resolution in seconds.
pub const ENERGY_STEP: f64 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SectionKind {
    Intro,
    Verse,
    Chorus,
    Break,
    Outro,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub start: f64,
    pub end: f64,
    pub kind: SectionKind,
    /// Mean energy 0..1 relative to the track.
    pub energy: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    pub version: u32,
    /// Tempo fitted over the whole song.
    pub bpm: f64,
    /// Tempo of the first [`START_SECS`] seconds, if it can be measured.
    #[serde(default)]
    pub bpm_start: Option<f64>,
    /// True when parts of the song run at a clearly different tempo.
    #[serde(default)]
    pub tempo_changes: bool,
    pub beats: Vec<f64>,
    pub downbeats: Vec<f64>,
    /// Loudness 0..1 every `ENERGY_STEP` seconds.
    pub energy: Vec<f32>,
    pub sections: Vec<Section>,
    pub duration: f64,
    /// Integrated loudness (EBU R128) in LUFS; None for silence.
    #[serde(default)]
    pub loudness: Option<f64>,
    /// Where the music starts (after leading silence), in seconds.
    #[serde(default)]
    pub cue_in: f64,
    /// Where the music is over for a mix: start of a fade-out, trailing
    /// silence or a hidden track. None = plays to the end of the file.
    #[serde(default)]
    pub cue_out: Option<f64>,
    /// Musical key; None when no key stands out (#81).
    #[serde(default)]
    pub key: Option<crate::key::Key>,
}

impl Analysis {
    /// The tempo to show for the song: the average, or the tempo at the
    /// start when the song changes tempo or no average could be fitted.
    pub fn display_bpm(&self) -> Option<f64> {
        let average = (self.bpm > 0.0 && !self.tempo_changes).then_some(self.bpm);
        average
            .or(self.bpm_start)
            .or((self.bpm > 0.0).then_some(self.bpm))
    }

    /// Index of the last beat at or before `t`, and the phase (0..1) to the next one.
    pub fn beat_at(&self, t: f64) -> Option<(usize, f64)> {
        let i = self.beats.partition_point(|b| *b <= t);
        if i == 0 {
            return None;
        }
        let b = self.beats[i - 1];
        let next = self
            .beats
            .get(i)
            .copied()
            .unwrap_or(b + 60.0 / self.bpm.max(1.0));
        Some((i - 1, ((t - b) / (next - b)).clamp(0.0, 1.0)))
    }

    /// Tempo of the music around `t` from the beats nearby (the beats follow
    /// tempo changes); the song's tempo where there are too few beats.
    pub fn tempo_at(&self, t: f64) -> f64 {
        let i = self.beats.partition_point(|b| *b <= t);
        let from = i.saturating_sub(4);
        let to = (i + 4).min(self.beats.len());
        let mut gaps: Vec<f64> = self.beats[from..to]
            .windows(2)
            .map(|w| w[1] - w[0])
            .filter(|g| *g > 0.0)
            .collect();
        if gaps.len() < 2 {
            return self.bpm;
        }
        gaps.sort_by(f64::total_cmp);
        60.0 / gaps[gaps.len() / 2]
    }

    pub fn energy_at(&self, t: f64) -> f32 {
        let i = (t / ENERGY_STEP).max(0.0) as usize;
        self.energy.get(i).copied().unwrap_or(0.0)
    }

    pub fn section_at(&self, t: f64) -> Option<&Section> {
        self.sections.iter().find(|s| t >= s.start && t < s.end)
    }

    /// Where `t` is in its bar, counted in beats from the bar's downbeat
    /// (with the fraction of the current beat), and the beats of that bar.
    /// `None` without downbeats (#303).
    pub fn bar_beat_at(&self, t: f64) -> Option<(f64, usize)> {
        let (i, frac) = self.beat_at(t)?;
        // Beat index of every downbeat.
        let starts: Vec<usize> = self
            .downbeats
            .iter()
            .map(|d| self.beats.partition_point(|b| *b < d - 1e-6))
            .collect();
        let k = starts.partition_point(|j| *j <= i);
        let bar_len = |a: usize, b: usize| b.saturating_sub(a).max(1);
        let (start, len) = match (k.checked_sub(1).and_then(|k| starts.get(k)), starts.get(k)) {
            (Some(&a), Some(&b)) => (a, bar_len(a, b)),
            (Some(&a), None) => {
                // After the last downbeat: the bar before tells its length.
                let len = k
                    .checked_sub(2)
                    .and_then(|p| starts.get(p))
                    .map_or(4, |&p| bar_len(p, a));
                (a, len)
            }
            (None, Some(&b)) => {
                // Before the first downbeat: count back from it.
                let len = starts.get(1).map_or(4, |&n| bar_len(b, n));
                let pos = (len - (b - i) % len) % len;
                return Some((pos as f64 + frac, len));
            }
            (None, None) => return None,
        };
        Some(((i - start) as f64 + frac, len))
    }

    /// True when beat `i` is a downbeat (first beat of a bar).
    pub fn is_downbeat(&self, i: usize) -> bool {
        self.beats
            .get(i)
            .is_some_and(|b| self.downbeats.iter().any(|d| (d - b).abs() < 1e-6))
    }
}

/// Analyses decoded audio.
pub fn analyze(pcm: &Pcm) -> Analysis {
    let mono: Vec<f32> = pcm
        .samples
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[l, r]| 0.5 * (l + r))
        .collect();
    let mut a = analyze_mono(&mono, pcm.rate as f64);
    let (cue_in, cue_out) = cue_points(&mono, pcm.rate as f64);
    a.cue_in = cue_in;
    a.cue_out = cue_out;
    a.key = crate::key::detect(&mono, pcm.rate as f64);
    a.loudness = crate::loudness::integrated_lufs(pcm);
    a
}

/// Beats at the very end of a partial analysis are left out: the tracker
/// has not heard what follows them yet.
pub const PARTIAL_TAIL_SECS: f64 = 1.5;

/// Analyses the first part of a song while the rest is still being decoded
/// or captured (#229): beats, downbeats, energy and sections of `mono`
/// only. Loudness, key and cue points need the whole song and stay empty;
/// beats closer than [`PARTIAL_TAIL_SECS`] to the end are dropped. Not
/// cached: the final analysis of the whole song replaces it.
pub fn analyze_partial(mono: &[f32], rate: f64) -> Analysis {
    let mut a = analyze_mono(mono, rate);
    let end = a.duration - PARTIAL_TAIL_SECS;
    a.beats.retain(|b| *b <= end);
    a.downbeats.retain(|b| *b <= end);
    a
}

/// Tempo, beats, energy and sections of mono audio.
fn analyze_mono(mono: &[f32], rate: f64) -> Analysis {
    let duration = mono.len() as f64 / rate;
    let (flux, low) = onset_envelopes(mono);
    let hop_secs = HOP as f64 / rate;

    // Flux frame i is centred at i * hop + FRAME / 2.
    let offset = FRAME as f64 / 2.0 / rate;
    let rough_bpm = estimate_tempo(&flux, hop_secs);
    // Beat tracking: the beats follow the music where it drifts, speeds
    // up or slows down, instead of one evenly spaced grid (#197).
    let tracked = track_beats(&flux, hop_secs, rough_bpm, duration - offset);
    let fitted = refine_bpm(&tracked);
    let bpm = fitted.unwrap_or(rough_bpm);
    let windows = window_tempos(&flux, hop_secs);
    let bpm_start = windows.first().copied().flatten();
    let tempo_changes = fitted.is_none()
        || windows
            .iter()
            .flatten()
            .any(|w| !same_tempo(*w, bpm, TEMPO_TOLERANCE));
    let beats: Vec<f64> = tracked
        .into_iter()
        .map(|b| ((b + offset) * 1000.0).round() / 1000.0)
        .collect();
    let downbeats = choose_downbeats(&beats, &low, hop_secs, offset);
    let energy = energy_curve(mono, rate);
    let sections = find_sections(&downbeats, &energy, duration);
    Analysis {
        version: ANALYSIS_VERSION,
        bpm,
        bpm_start,
        tempo_changes,
        beats,
        downbeats,
        energy,
        sections,
        duration,
        ..Default::default()
    }
}

/// Level below which audio counts as silence, in dBFS RMS.
const SILENCE_DB: f64 = -48.0;
/// Silence this long in the second half ends the song (hidden tracks).
const HIDDEN_GAP_SECS: f64 = 8.0;
/// A fade-out is this far below the song's typical level.
const FADE_DB: f64 = 10.0;
/// Shortest fade-out that moves the cue-out point.
const MIN_FADE_SECS: f64 = 3.0;

/// Cue-in and cue-out points from leading/trailing silence, hidden tracks
/// and fade-outs, at 0.1 s resolution.
pub fn cue_points(mono: &[f32], rate: f64) -> (f64, Option<f64>) {
    let win = ((rate * 0.1) as usize).max(1);
    let db: Vec<f64> = mono
        .chunks(win)
        .map(|c| {
            let ms = c.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / c.len() as f64;
            10.0 * ms.max(1e-12).log10()
        })
        .collect();
    let duration = mono.len() as f64 / rate;
    let t = |i: usize| ((i as f64 * win as f64 / rate) * 100.0).round() / 100.0;
    let loud = |d: &f64| *d > SILENCE_DB;
    let Some(first) = db.iter().position(loud) else {
        return (0.0, None);
    };
    let last = db.iter().rposition(loud).unwrap_or(first);
    let cue_in = if t(first) < 0.3 { 0.0 } else { t(first) };
    // End of the music: the first long gap in the second half, else the
    // last sound.
    let gap = (HIDDEN_GAP_SECS * rate / win as f64) as usize;
    let half = db.len() / 2;
    let mut end = last + 1;
    let mut run = 0;
    for (i, d) in db.iter().enumerate().take(last + 1).skip(half) {
        if loud(d) {
            run = 0;
        } else {
            run += 1;
            if run >= gap {
                end = i + 1 - run;
                break;
            }
        }
    }
    // Typical level: median of the sounding windows.
    let mut levels: Vec<f64> = db[first..end].iter().copied().filter(loud).collect();
    levels.sort_by(f64::total_cmp);
    let median = levels.get(levels.len() / 2).copied().unwrap_or(SILENCE_DB);
    let mut fade = end;
    while fade > first.max(half) && db[fade - 1] < median - FADE_DB {
        fade -= 1;
    }
    let out = if t(end) - t(fade) >= MIN_FADE_SECS {
        fade
    } else {
        end
    };
    let cue_out = (duration - t(out) >= 0.5).then(|| t(out));
    (cue_in, cue_out)
}

/// Spectral flux (all bands) and low-band (kick) flux per hop.
fn onset_envelopes(mono: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FRAME);
    let window: Vec<f32> = (0..FRAME)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / FRAME as f32).cos())
        .collect();
    let bins = FRAME / 2;
    let low_bins = 8; // ~0-350 Hz at 44.1/48 kHz
    let mut prev = vec![0f32; bins];
    let mut flux = Vec::new();
    let mut low = Vec::new();
    let mut buf = vec![Complex::new(0f32, 0f32); FRAME];
    let mut pos = 0;
    while pos + FRAME <= mono.len() {
        for i in 0..FRAME {
            buf[i] = Complex::new(mono[pos + i] * window[i], 0.0);
        }
        fft.process(&mut buf);
        let mut f = 0f32;
        let mut l = 0f32;
        for k in 1..bins {
            let mag = (1.0 + buf[k].norm()).ln();
            let d = (mag - prev[k]).max(0.0);
            f += d;
            if k < low_bins {
                l += d;
            }
            prev[k] = mag;
        }
        flux.push(f);
        low.push(l);
        pos += HOP;
    }
    (normalize(flux), normalize(low))
}

fn normalize(mut v: Vec<f32>) -> Vec<f32> {
    let max = v.iter().cloned().fold(0f32, f32::max);
    if max > 0.0 {
        for x in &mut v {
            *x /= max;
        }
    }
    v
}

/// Tempo from the autocorrelation of the onset envelope, preferring 90-140 BPM.
fn estimate_tempo(flux: &[f32], hop_secs: f64) -> f64 {
    let mean = flux.iter().sum::<f32>() / flux.len().max(1) as f32;
    let x: Vec<f32> = flux.iter().map(|v| v - mean).collect();
    let min_lag = (60.0 / 190.0 / hop_secs).floor() as usize;
    let max_lag = (60.0 / 65.0 / hop_secs).ceil() as usize;
    let mut best = (0usize, f64::MIN);
    for lag in min_lag.max(1)..=max_lag.min(x.len().saturating_sub(1)) {
        let mut s = 0f64;
        for i in lag..x.len() {
            s += (x[i] * x[i - lag]) as f64;
        }
        s /= (x.len() - lag) as f64;
        let bpm = 60.0 / (lag as f64 * hop_secs);
        // Log-Gaussian preference around 120 BPM resolves double/half tempo.
        let w = (-0.5 * ((bpm / 120.0).log2() / 0.6).powi(2)).exp();
        let score = s * w;
        if score > best.1 {
            best = (lag, score);
        }
    }
    if best.0 == 0 {
        return 120.0;
    }
    // Refine with parabolic interpolation on the raw autocorrelation.
    let ac = |lag: usize| -> f64 {
        if lag == 0 || lag >= x.len() {
            return 0.0;
        }
        (lag..x.len())
            .map(|i| (x[i] * x[i - lag]) as f64)
            .sum::<f64>()
            / (x.len() - lag) as f64
    };
    let (a, b, c) = (ac(best.0 - 1), ac(best.0), ac(best.0 + 1));
    let denom = a - 2.0 * b + c;
    let shift = if denom.abs() > 1e-12 {
        (0.5 * (a - c) / denom).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    let bpm = 60.0 / ((best.0 as f64 + shift) * hop_secs);
    (bpm * 10.0).round() / 10.0
}

/// Evenly spaced beats at `bpm`, with the phase that best matches the onsets.
fn beat_grid(flux: &[f32], hop_secs: f64, bpm: f64, duration: f64) -> Vec<f64> {
    let period = 60.0 / bpm;
    let steps = 64;
    let mut best = (0.0, f64::MIN);
    for s in 0..steps {
        let phase = period * s as f64 / steps as f64;
        let mut t = phase;
        let mut sum = 0f64;
        while t < duration {
            let i = (t / hop_secs).round() as usize;
            // Small tolerance window around the expected beat.
            let v = (i.saturating_sub(1)..=i + 1)
                .filter_map(|j| flux.get(j))
                .cloned()
                .fold(0f32, f32::max);
            sum += v as f64;
            t += period;
        }
        if sum > best.1 {
            best = (phase, sum);
        }
    }
    let mut beats = Vec::new();
    let mut t = best.0;
    while t < duration {
        beats.push((t * 1000.0).round() / 1000.0);
        t += period;
    }
    beats
}

/// Moves each grid beat to the strongest onset within ±15 % of a period.
fn snap_beats(grid: &[f64], flux: &[f32], hop_secs: f64, period: f64) -> Vec<f64> {
    let tol = (0.15 * period / hop_secs).round() as isize;
    grid.iter()
        .map(|b| {
            let c = (b / hop_secs).round() as isize;
            let mut best = (c, f32::MIN);
            for j in (c - tol)..=(c + tol) {
                if let Some(v) = usize::try_from(j).ok().and_then(|j| flux.get(j)) {
                    if *v > best.1 + 1e-6 {
                        best = (j, *v);
                    }
                }
            }
            best.0 as f64 * hop_secs
        })
        .collect()
}

/// Length of the windows the tempo is measured in, the first one being the
/// song's start.
pub const START_SECS: f64 = 30.0;
/// Relative tempo difference that counts as a tempo change.
const TEMPO_TOLERANCE: f64 = 0.04;

/// Tempo of each full [`START_SECS`] window (a shorter song: one window over
/// all of it); `None` where no tempo could be fitted.
fn window_tempos(flux: &[f32], hop_secs: f64) -> Vec<Option<f64>> {
    let len = (START_SECS / hop_secs) as usize;
    let windows: Vec<&[f32]> = if flux.len() < len {
        vec![flux]
    } else {
        flux.chunks_exact(len).collect()
    };
    windows
        .into_iter()
        .map(|w| {
            let secs = w.len() as f64 * hop_secs;
            let rough = estimate_tempo(w, hop_secs);
            let grid = beat_grid(w, hop_secs, rough, secs);
            refine_bpm(&snap_beats(&grid, w, hop_secs, 60.0 / rough))
        })
        .collect()
}

/// Same tempo within `tol`, also when one is measured at double or half speed.
fn same_tempo(a: f64, b: f64, tol: f64) -> bool {
    [1.0, 2.0, 0.5]
        .iter()
        .any(|k| ((a * k) / b - 1.0).abs() <= tol)
}

/// Tempo from a least-squares line through the snapped beats.
fn refine_bpm(beats: &[f64]) -> Option<f64> {
    if beats.len() < 8 {
        return None;
    }
    let n = beats.len() as f64;
    let mx = (n - 1.0) / 2.0;
    let my = beats.iter().sum::<f64>() / n;
    let (mut sxy, mut sxx) = (0.0, 0.0);
    for (i, y) in beats.iter().enumerate() {
        let dx = i as f64 - mx;
        sxy += dx * (y - my);
        sxx += dx * dx;
    }
    let period = sxy / sxx;
    (period > 0.0).then(|| ((60.0 / period) * 10.0).round() / 10.0)
}

/// Length of the windows the local tempo is measured in, and their step.
const LOCAL_WINDOW_SECS: f64 = 8.0;
const LOCAL_STEP_SECS: f64 = 2.0;
/// How far the local tempo may move from the song's tempo (factor).
const LOCAL_RANGE: f64 = 1.3;
/// How strictly beats keep the local tempo (dynamic programming penalty
/// for a beat interval that differs from the local beat period).
const TIGHTNESS: f64 = 100.0;

/// Beat period (in frames) for every frame: the tempo of the
/// [`LOCAL_WINDOW_SECS`] around it, kept near the song's tempo so it does
/// not jump to double or half time. Weak windows (breaks) take the song's.
fn local_periods(flux: &[f32], hop_secs: f64, period: f64) -> Vec<f64> {
    let n = flux.len();
    let win = (LOCAL_WINDOW_SECS / hop_secs) as usize;
    let step = ((LOCAL_STEP_SECS / hop_secs) as usize).max(1);
    let min_lag = ((period / LOCAL_RANGE).floor() as usize).max(2);
    let max_lag = (period * LOCAL_RANGE).ceil() as usize;
    if n < win || max_lag * 3 > win {
        return vec![period; n];
    }
    // (centre frame, period) per window.
    let mut points: Vec<(f64, f64)> = Vec::new();
    let mut start = 0;
    while start + win <= n {
        let w = &flux[start..start + win];
        let mean = w.iter().sum::<f32>() / win as f32;
        let x: Vec<f32> = w.iter().map(|v| v - mean).collect();
        let energy: f64 = x.iter().map(|v| (v * v) as f64).sum::<f64>() / win as f64;
        let ac = |lag: usize| -> f64 {
            (lag..win).map(|i| (x[i] * x[i - lag]) as f64).sum::<f64>() / (win - lag) as f64
        };
        let mut best = (0usize, f64::MIN);
        for lag in min_lag..=max_lag {
            let v = ac(lag);
            if v > best.1 {
                best = (lag, v);
            }
        }
        let centre = (start + win / 2) as f64;
        // A clear periodicity: interpolate the peak; else the song's tempo.
        let p = if energy > 1e-9 && best.1 > 0.2 * energy && best.0 > min_lag && best.0 < max_lag {
            let (a, b, c) = (ac(best.0 - 1), best.1, ac(best.0 + 1));
            let denom = a - 2.0 * b + c;
            let shift = if denom.abs() > 1e-12 {
                (0.5 * (a - c) / denom).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            best.0 as f64 + shift
        } else {
            period
        };
        points.push((centre, p));
        start += step;
    }
    // Median of three neighbouring windows against single outliers.
    let smooth: Vec<(f64, f64)> = (0..points.len())
        .map(|i| {
            let mut v: Vec<f64> = points[i.saturating_sub(1)..(i + 2).min(points.len())]
                .iter()
                .map(|p| p.1)
                .collect();
            v.sort_by(f64::total_cmp);
            (points[i].0, v[v.len() / 2])
        })
        .collect();
    (0..n)
        .map(|f| {
            let f = f as f64;
            let i = smooth.partition_point(|p| p.0 <= f);
            match (i.checked_sub(1).map(|j| smooth[j]), smooth.get(i)) {
                (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (f - a.0) / (b.0 - a.0),
                (Some(a), None) => a.1,
                (None, Some(b)) => b.1,
                (None, None) => period,
            }
        })
        .collect()
}

/// Beats that follow the music (dynamic programming beat tracking after
/// Ellis 2007): every beat sits on a strong onset, and the interval to the
/// previous beat stays close to the local beat period. Returns beat times
/// (frame centres, sub-frame accurate) covering the whole song; before the
/// first and after the last tracked beat the local period continues.
fn track_beats(flux: &[f32], hop_secs: f64, bpm: f64, duration: f64) -> Vec<f64> {
    let n = flux.len();
    let period = 60.0 / bpm / hop_secs;
    if n < 4 || !period.is_finite() || period < 2.0 {
        return Vec::new();
    }
    let periods = local_periods(flux, hop_secs, period);
    // Onset strength in units of its standard deviation.
    let mean = flux.iter().map(|v| *v as f64).sum::<f64>() / n as f64;
    let sd = (flux.iter().map(|v| (*v as f64 - mean).powi(2)).sum::<f64>() / n as f64).sqrt();
    let onset: Vec<f64> = flux.iter().map(|v| *v as f64 / sd.max(1e-9)).collect();
    let mut score = vec![0f64; n];
    let mut back: Vec<Option<usize>> = vec![None; n];
    for i in 0..n {
        let p = periods[i];
        let lo = i.saturating_sub((2.0 * p).round() as usize);
        let hi = i.saturating_sub((p / 2.0).round() as usize);
        let mut best: Option<(usize, f64)> = None;
        if i >= (p / 2.0).round() as usize {
            for (j, prev) in score.iter().enumerate().take(hi + 1).skip(lo) {
                let d = ((i - j) as f64 / p).ln();
                let v = prev - TIGHTNESS * d * d;
                if best.is_none_or(|b| v > b.1) {
                    best = Some((j, v));
                }
            }
        }
        match best {
            Some((j, v)) if v > 0.0 => {
                score[i] = onset[i] + v;
                back[i] = Some(j);
            }
            _ => score[i] = onset[i],
        }
    }
    // The last beat: the last local maximum of the score that is not weak
    // (the score grows along the song, so the global maximum is no help).
    let peaks: Vec<usize> = (1..n.saturating_sub(1))
        .filter(|&i| score[i] > score[i - 1] && score[i] >= score[i + 1])
        .collect();
    let mut values: Vec<f64> = peaks.iter().map(|&i| score[i]).collect();
    values.sort_by(f64::total_cmp);
    let Some(median) = values.get(values.len() / 2).copied() else {
        return Vec::new();
    };
    let Some(mut i) = peaks
        .iter()
        .rev()
        .copied()
        .find(|&i| score[i] >= 0.5 * median)
    else {
        return Vec::new();
    };
    let mut frames = vec![i];
    while let Some(j) = back[i] {
        frames.push(j);
        i = j;
    }
    frames.reverse();
    // Sub-frame position from the onset peak around each beat frame.
    let mut beats: Vec<f64> = frames
        .iter()
        .map(|&f| {
            let shift = if f > 0 && f + 1 < n {
                let (a, b, c) = (flux[f - 1] as f64, flux[f] as f64, flux[f + 1] as f64);
                let denom = a - 2.0 * b + c;
                if b >= a && b >= c && denom.abs() > 1e-12 {
                    (0.5 * (a - c) / denom).clamp(-0.5, 0.5)
                } else {
                    0.0
                }
            } else {
                0.0
            };
            (f as f64 + shift) * hop_secs
        })
        .collect();
    // Continue at the local period to the start and the end of the song.
    let period_at = |t: f64| {
        let f = ((t / hop_secs).round().max(0.0) as usize).min(n - 1);
        periods[f] * hop_secs
    };
    let mut head = Vec::new();
    let mut t = beats[0] - period_at(beats[0]);
    while t >= 0.0 {
        head.push(t);
        t -= period_at(t);
    }
    head.reverse();
    let mut t = beats[beats.len() - 1] + period_at(beats[beats.len() - 1]);
    while t < duration {
        beats.push(t);
        t += period_at(t);
    }
    head.extend(beats);
    head.into_iter().filter(|b| *b < duration).collect()
}

/// Every fourth beat, starting where the kick is strongest.
fn choose_downbeats(beats: &[f64], low: &[f32], hop_secs: f64, offset: f64) -> Vec<f64> {
    let mut best = (0usize, f32::MIN);
    for start in 0..4 {
        let s: f32 = beats
            .iter()
            .skip(start)
            .step_by(4)
            .filter_map(|b| {
                let c = ((b - offset) / hop_secs).round() as isize;
                (c - 1..=c + 1)
                    .filter_map(|j| usize::try_from(j).ok().and_then(|j| low.get(j)))
                    .cloned()
                    .reduce(f32::max)
            })
            .sum();
        if s > best.1 + 1e-6 {
            best = (start, s);
        }
    }
    beats.iter().skip(best.0).step_by(4).copied().collect()
}

fn energy_curve(mono: &[f32], rate: f64) -> Vec<f32> {
    let step = (ENERGY_STEP * rate) as usize;
    let rms: Vec<f32> = mono
        .chunks(step.max(1))
        .map(|c| (c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32).sqrt())
        .collect();
    // Smooth over ~1 s so single hits do not dominate.
    let k = 5usize;
    let smooth: Vec<f32> = (0..rms.len())
        .map(|i| {
            let a = i.saturating_sub(k);
            let b = (i + k + 1).min(rms.len());
            rms[a..b].iter().sum::<f32>() / (b - a) as f32
        })
        .collect();
    normalize(smooth)
}

/// Groups bars into sections of similar energy and labels them.
fn find_sections(downbeats: &[f64], energy: &[f32], duration: f64) -> Vec<Section> {
    if duration <= 0.0 {
        return Vec::new();
    }
    let mean = |a: f64, b: f64| -> f32 {
        let i = (a / ENERGY_STEP) as usize;
        let j = ((b / ENERGY_STEP) as usize).clamp(i + 1, energy.len().max(i + 1));
        let s = &energy[i.min(energy.len())..j.min(energy.len())];
        if s.is_empty() {
            0.0
        } else {
            s.iter().sum::<f32>() / s.len() as f32
        }
    };
    // Phrases of 8 bars (or the whole track for very short material).
    let mut bounds: Vec<f64> = downbeats.iter().step_by(8).copied().collect();
    if bounds.first().is_none_or(|b| *b > 0.0) {
        bounds.insert(0, 0.0);
    }
    bounds.push(duration);
    bounds.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    let mut raw: Vec<(f64, f64, f32)> = bounds
        .windows(2)
        .map(|w| (w[0], w[1], mean(w[0], w[1])))
        .collect();
    // Merge neighbours with similar energy.
    let mut merged: Vec<(f64, f64, f32)> = Vec::new();
    for s in raw.drain(..) {
        match merged.last_mut() {
            Some(last) if (last.2 - s.2).abs() < 0.12 => {
                let len_a = last.1 - last.0;
                let len_b = s.1 - s.0;
                last.2 = (last.2 * len_a as f32 + s.2 * len_b as f32) / (len_a + len_b) as f32;
                last.1 = s.1;
            }
            _ => merged.push(s),
        }
    }
    let n = merged.len();
    let emax = merged.iter().map(|s| s.2).fold(0f32, f32::max).max(1e-6);
    merged
        .into_iter()
        .enumerate()
        .map(|(i, (start, end, e))| {
            let rel = e / emax;
            let kind = if i == 0 && n > 2 && rel < 0.7 {
                SectionKind::Intro
            } else if i == n - 1 && n > 2 && rel < 0.7 {
                SectionKind::Outro
            } else if rel >= 0.85 && n > 1 {
                SectionKind::Chorus
            } else if rel < 0.5 {
                SectionKind::Break
            } else {
                SectionKind::Verse
            };
            Section {
                start,
                end,
                kind,
                energy: e,
            }
        })
        .collect()
}

/// Analysis cache on disk, keyed by a fast hash of the file's content
/// (`waveform::content_hash`), so renamed or moved songs keep theirs.
pub struct AnalysisCache {
    dir: PathBuf,
}

impl AnalysisCache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn file(&self, path: &Path) -> Option<PathBuf> {
        let hash = crate::waveform::content_hash(path)?;
        Some(self.dir.join(format!("{hash}-v{ANALYSIS_VERSION}.json")))
    }

    /// True when the song's analysis is on disk.
    pub fn has(&self, path: &Path) -> bool {
        self.file(path).is_some_and(|f| f.is_file())
    }

    pub fn get(&self, path: &Path) -> Option<Analysis> {
        let s = std::fs::read_to_string(self.file(path)?).ok()?;
        serde_json::from_str(&s).ok()
    }

    pub fn put(&self, path: &Path, a: &Analysis) {
        let _ = std::fs::create_dir_all(&self.dir);
        if let (Some(f), Ok(json)) = (self.file(path), serde_json::to_string(a)) {
            let _ = std::fs::write(f, json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clicks(bpm: f64, secs: f64, accent_every: usize) -> Pcm {
        let rate = 44_100u32;
        let frames = (secs * rate as f64) as usize;
        let period = 60.0 / bpm * rate as f64;
        let offset = 0.25 * rate as f64;
        let mut samples = vec![0f32; frames * 2];
        let mut k = 0usize;
        loop {
            let start = (offset + k as f64 * period) as usize;
            if start >= frames {
                break;
            }
            let accent = k.is_multiple_of(accent_every);
            let (freq, amp) = if accent { (60.0, 0.9) } else { (1500.0, 0.5) };
            for i in 0..(rate as usize / 25).min(frames - start) {
                let env = (-(i as f32) / (rate as f32 / 120.0)).exp();
                let v =
                    amp * env * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin();
                samples[(start + i) * 2] = v;
                samples[(start + i) * 2 + 1] = v;
            }
            k += 1;
        }
        Pcm { rate, samples }
    }

    #[test]
    fn finds_tempo_and_beats() {
        for bpm in [100.0, 124.0, 128.0] {
            let a = analyze(&clicks(bpm, 30.0, 4));
            assert!((a.bpm - bpm).abs() < 1.0, "expected {bpm}, got {}", a.bpm);
            let period = 60.0 / bpm;
            // Every detected beat within 25 ms (one light frame) of a click.
            for beat in a.beats.iter().filter(|b| **b < 25.0) {
                let k = ((beat - 0.25) / period).round();
                let err = (beat - (0.25 + k * period)).abs();
                assert!(err < 0.025, "{bpm} BPM: beat {beat} is {err:.3} s off");
            }
        }
    }

    /// Clicks at the given times (accent on every fourth), like `clicks`.
    fn clicks_at(times: &[f64], secs: f64) -> Pcm {
        let rate = 44_100u32;
        let frames = (secs * rate as f64) as usize;
        let mut samples = vec![0f32; frames * 2];
        for (k, t) in times.iter().enumerate() {
            let start = (t * rate as f64) as usize;
            if start >= frames {
                break;
            }
            let (freq, amp) = if k % 4 == 0 {
                (60.0, 0.9)
            } else {
                (1500.0, 0.5)
            };
            for i in 0..(rate as usize / 25).min(frames - start) {
                let env = (-(i as f32) / (rate as f32 / 120.0)).exp();
                let v =
                    amp * env * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin();
                samples[(start + i) * 2] = v;
                samples[(start + i) * 2 + 1] = v;
            }
        }
        Pcm { rate, samples }
    }

    /// Beat times from a tempo curve (BPM at time t).
    fn times(secs: f64, bpm: impl Fn(f64) -> f64) -> Vec<f64> {
        let mut out = Vec::new();
        let mut t = 0.25;
        while t < secs {
            out.push(t);
            t += 60.0 / bpm(t);
        }
        out
    }

    /// Every real beat (away from the ends) has a detected beat within
    /// 25 ms, and there are no extra beats in between.
    fn assert_follows(a: &Analysis, truth: &[f64], secs: f64) {
        for t in truth.iter().filter(|t| **t > 3.0 && **t < secs - 3.0) {
            let err = a
                .beats
                .iter()
                .map(|b| (b - t).abs())
                .fold(f64::MAX, f64::min);
            assert!(err < 0.025, "beat at {t:.3} missed by {err:.3} s");
        }
        let inner = |v: &[f64]| v.iter().filter(|t| **t > 3.0 && **t < secs - 3.0).count();
        let (found, real) = (inner(&a.beats) as i64, inner(truth) as i64);
        assert!((found - real).abs() <= 1, "{found} beats for {real}");
    }

    #[test]
    fn beats_follow_a_tempo_that_speeds_up() {
        // A band speeding up from 116 to 132 BPM over 40 s.
        let secs = 40.0;
        let truth = times(secs, |t| 116.0 + 16.0 * t / secs);
        let a = analyze(&clicks_at(&truth, secs));
        assert_follows(&a, &truth, secs);
    }

    #[test]
    fn beats_follow_a_band_that_drags_and_rushes() {
        // 120 BPM, a slower part (110) in the middle and slight human timing.
        let secs = 50.0;
        let truth: Vec<f64> = times(secs, |t| {
            if (18.0..32.0).contains(&t) {
                110.0
            } else {
                120.0
            }
        })
        .into_iter()
        .enumerate()
        .map(|(k, t)| t + 0.008 * ((k * 7 % 5) as f64 - 2.0))
        .collect();
        let a = analyze(&clicks_at(&truth, secs));
        assert_follows(&a, &truth, secs);
        assert!(
            (a.tempo_at(25.0) - 110.0).abs() < 3.0,
            "{}",
            a.tempo_at(25.0)
        );
        assert!((a.tempo_at(8.0) - 120.0).abs() < 3.0, "{}", a.tempo_at(8.0));
    }

    #[test]
    fn steady_song_shows_its_average_tempo() {
        let a = analyze(&clicks(124.0, 70.0, 4));
        assert!(!a.tempo_changes);
        let shown = a.display_bpm().unwrap();
        assert!((shown - 124.0).abs() < 1.0, "got {shown}");
    }

    #[test]
    fn song_with_two_tempos_shows_the_start_tempo() {
        let mut pcm = clicks(124.0, 60.0, 4);
        pcm.samples.extend(clicks(96.0, 60.0, 4).samples);
        let a = analyze(&pcm);
        assert!(a.tempo_changes);
        let shown = a.display_bpm().unwrap();
        assert!((shown - 124.0).abs() < 1.0, "got {shown}");
    }

    #[test]
    fn tempo_comparison_ignores_double_and_half_time() {
        assert!(same_tempo(61.0, 122.0, 0.04));
        assert!(same_tempo(240.0, 120.0, 0.04));
        assert!(!same_tempo(100.0, 122.0, 0.04));
    }

    #[test]
    fn downbeats_follow_the_accent() {
        let a = analyze(&clicks(120.0, 30.0, 4));
        // Accented clicks are at 0.25 + 2 s * n.
        for d in a.downbeats.iter().take(5) {
            let x = ((d - 0.25) / 2.0).fract();
            assert!(!(0.05..=0.95).contains(&x), "downbeat {d} not on accent");
        }
    }

    #[test]
    fn analysis_is_deterministic() {
        let pcm = clicks(120.0, 10.0, 4);
        assert_eq!(analyze(&pcm), analyze(&pcm));
    }

    #[test]
    fn quiet_then_loud_gives_break_and_chorus() {
        let mut pcm = clicks(120.0, 64.0, 4);
        let half = pcm.samples.len() / 2;
        for s in &mut pcm.samples[..half] {
            *s *= 0.2;
        }
        let a = analyze(&pcm);
        let first = a.section_at(5.0).unwrap();
        let last = a.section_at(60.0).unwrap();
        assert!(first.energy < last.energy);
        assert_eq!(last.kind, SectionKind::Chorus);
    }

    fn tone(levels: &[(f64, f32, f32)]) -> Vec<f32> {
        // (seconds, start amplitude, end amplitude) at 1 kHz sample rate.
        let mut out = Vec::new();
        for (secs, a, b) in levels {
            let n = (secs * 1000.0) as usize;
            for i in 0..n {
                let amp = a + (b - a) * i as f32 / n as f32;
                out.push(amp * (i as f32 * 0.7).sin());
            }
        }
        out
    }

    #[test]
    fn cue_points_skip_silence_and_fade_out() {
        let mono = tone(&[
            (3.0, 0.0, 0.0),
            (20.0, 0.5, 0.5),
            (10.0, 0.5, 0.0),
            (5.0, 0.0, 0.0),
        ]);
        let (cue_in, cue_out) = cue_points(&mono, 1000.0);
        assert!((cue_in - 3.0).abs() < 0.15, "{cue_in}");
        let out = cue_out.unwrap();
        assert!((23.0..30.0).contains(&out), "{out}");
    }

    #[test]
    fn cue_out_stops_before_a_hidden_track() {
        let mono = tone(&[(20.0, 0.5, 0.5), (15.0, 0.0, 0.0), (5.0, 0.5, 0.5)]);
        let (cue_in, cue_out) = cue_points(&mono, 1000.0);
        assert_eq!(cue_in, 0.0);
        assert!((cue_out.unwrap() - 20.0).abs() < 0.15, "{cue_out:?}");
    }

    #[test]
    fn full_song_has_no_cue_out() {
        let mono = tone(&[(30.0, 0.5, 0.5)]);
        assert_eq!(cue_points(&mono, 1000.0), (0.0, None));
    }

    #[test]
    fn beat_phase() {
        let a = Analysis {
            version: 1,
            bpm: 120.0,
            bpm_start: None,
            tempo_changes: false,
            beats: vec![0.0, 0.5, 1.0],
            downbeats: vec![0.0],
            energy: vec![],
            sections: vec![],
            duration: 1.5,
            ..Default::default()
        };
        assert_eq!(a.beat_at(0.75), Some((1, 0.5)));
        assert_eq!(a.beat_at(-1.0), None);
        assert!(a.is_downbeat(0));
        assert!(!a.is_downbeat(1));
    }

    #[test]
    fn cache_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("t.wav");
        std::fs::write(&file, b"x").unwrap();
        let cache = AnalysisCache::new(dir.path().join("cache"));
        let a = analyze(&clicks(120.0, 5.0, 4));
        assert!(cache.get(&file).is_none());
        cache.put(&file, &a);
        assert!(cache.has(&file));
        assert_eq!(cache.get(&file), Some(a));
    }
}
