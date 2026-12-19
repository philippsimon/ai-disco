//! Musical key detection (#81): a chromagram of the song is compared with
//! the Krumhansl-Kessler major and minor key profiles. Keys are shown in
//! Camelot notation (8A = A minor, 8B = C major), where neighbouring
//! numbers and the same number with the other letter mix well.

use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};

/// FFT size; at 44.1 kHz a bin is 5.4 Hz wide, fine enough above 100 Hz.
const FFT: usize = 8192;
/// At most this many windows are analysed, spread over the song.
const MAX_WINDOWS: usize = 160;
/// Pitch range used for the chromagram.
const MIN_HZ: f64 = 100.0;
const MAX_HZ: f64 = 2000.0;

const MAJOR: [f64; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const MINOR: [f64; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];

const NAMES: [&str; 12] = [
    "C", "D♭", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B",
];

/// A key: tonic pitch class (0 = C) and mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Key {
    pub tonic: u8,
    pub minor: bool,
}

impl Key {
    /// Camelot wheel number 1..=12.
    pub fn camelot_number(self) -> u8 {
        // Major keys step by fifths from C = 8B; a minor key shares the
        // number of its relative major (three semitones up).
        let major = if self.minor {
            (self.tonic + 3) % 12
        } else {
            self.tonic
        };
        ((major as u32 * 7 + 7) % 12) as u8 + 1
    }

    /// Camelot code, e.g. "8A".
    pub fn camelot(self) -> String {
        format!(
            "{}{}",
            self.camelot_number(),
            if self.minor { 'A' } else { 'B' }
        )
    }

    /// Musical name, e.g. "A minor" is "Am", "C major" is "C".
    pub fn name(self) -> String {
        format!(
            "{}{}",
            NAMES[self.tonic as usize % 12],
            if self.minor { "m" } else { "" }
        )
    }

    /// True when the two keys mix without a clash: same key, one step on
    /// the Camelot wheel, or the relative major/minor.
    pub fn compatible(self, other: Key) -> bool {
        let (a, b) = (self.camelot_number(), other.camelot_number());
        let step = (a as i32 - b as i32).rem_euclid(12);
        if self.minor == other.minor {
            step == 0 || step == 1 || step == 11
        } else {
            step == 0
        }
    }
}

/// A key as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyInfo {
    /// Camelot code, e.g. "8A".
    pub camelot: String,
    /// Musical name, e.g. "Am".
    pub name: String,
}

impl From<Key> for KeyInfo {
    fn from(k: Key) -> Self {
        Self {
            camelot: k.camelot(),
            name: k.name(),
        }
    }
}

/// Detects the key of a mono signal; `None` for silence or very short audio.
pub fn detect(mono: &[f32], rate: f64) -> Option<Key> {
    let chroma = chromagram(mono, rate)?;
    let mut best: Option<(f64, Key)> = None;
    for tonic in 0..12u8 {
        for (minor, profile) in [(false, &MAJOR), (true, &MINOR)] {
            let rotated: Vec<f64> = (0..12)
                .map(|i| profile[(i + 12 - tonic as usize) % 12])
                .collect();
            let r = correlation(&chroma, &rotated);
            if best.is_none_or(|(b, _)| r > b + 1e-12) {
                best = Some((r, Key { tonic, minor }));
            }
        }
    }
    best.filter(|(r, _)| *r > 0.0).map(|(_, k)| k)
}

/// Summed pitch-class energy of up to `MAX_WINDOWS` windows.
fn chromagram(mono: &[f32], rate: f64) -> Option<[f64; 12]> {
    if mono.len() < FFT || rate <= 0.0 {
        return None;
    }
    let count = (mono.len() / FFT).min(MAX_WINDOWS);
    let stride = (mono.len() - FFT) / count.max(1);
    let fft = FftPlanner::<f64>::new().plan_fft_forward(FFT);
    let window: Vec<f64> = (0..FFT)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / FFT as f64).cos())
        .collect();
    // Pitch class per FFT bin (None outside the range).
    let classes: Vec<Option<usize>> = (0..FFT / 2)
        .map(|b| {
            let hz = b as f64 * rate / FFT as f64;
            (MIN_HZ..=MAX_HZ).contains(&hz).then(|| {
                let midi = 69.0 + 12.0 * (hz / 440.0).log2();
                (midi.round() as i64).rem_euclid(12) as usize
            })
        })
        .collect();
    let mut chroma = [0.0f64; 12];
    let mut buf = vec![Complex::new(0.0, 0.0); FFT];
    for w in 0..count {
        let start = w * stride;
        for (i, c) in buf.iter_mut().enumerate() {
            *c = Complex::new(mono[start + i] as f64 * window[i], 0.0);
        }
        fft.process(&mut buf);
        let mut frame = [0.0f64; 12];
        for (b, class) in classes.iter().enumerate() {
            if let Some(c) = class {
                frame[*c] += buf[b].norm();
            }
        }
        // Normalise per window so loud parts do not dominate.
        let sum: f64 = frame.iter().sum();
        if sum > 1e-9 {
            for (c, f) in chroma.iter_mut().zip(frame) {
                *c += f / sum;
            }
        }
    }
    (chroma.iter().sum::<f64>() > 1e-9).then_some(chroma)
}

fn correlation(a: &[f64; 12], b: &[f64]) -> f64 {
    let ma = a.iter().sum::<f64>() / 12.0;
    let mb = b.iter().sum::<f64>() / 12.0;
    let (mut num, mut da, mut db) = (0.0, 0.0, 0.0);
    for i in 0..12 {
        let (x, y) = (a[i] - ma, b[i] - mb);
        num += x * y;
        da += x * x;
        db += y * y;
    }
    if da <= 0.0 || db <= 0.0 {
        0.0
    } else {
        num / (da * db).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 22_050.0;

    /// A chord progression of sine tones (MIDI notes), 2 s per chord.
    fn progression(chords: &[&[i32]], repeats: usize) -> Vec<f32> {
        let mut out = Vec::new();
        for _ in 0..repeats {
            for chord in chords {
                for i in 0..(2.0 * RATE) as usize {
                    let t = i as f64 / RATE;
                    let s: f64 = chord
                        .iter()
                        .map(|n| {
                            let hz = 440.0 * 2f64.powf((*n as f64 - 69.0) / 12.0);
                            (2.0 * std::f64::consts::PI * hz * t).sin()
                        })
                        .sum();
                    out.push((0.2 * s) as f32);
                }
            }
        }
        out
    }

    #[test]
    fn camelot_codes() {
        let k = |tonic, minor| Key { tonic, minor };
        assert_eq!(k(0, false).camelot(), "8B");
        assert_eq!(k(9, true).camelot(), "8A");
        assert_eq!(k(7, false).camelot(), "9B");
        assert_eq!(k(5, false).camelot(), "7B");
        assert_eq!(k(4, true).camelot(), "9A");
        assert_eq!(k(11, false).camelot(), "1B");
        assert_eq!(k(9, true).name(), "Am");
        assert_eq!(k(6, false).name(), "F♯");
    }

    #[test]
    fn compatible_keys() {
        let c = Key {
            tonic: 0,
            minor: false,
        };
        let g = Key {
            tonic: 7,
            minor: false,
        };
        let f = Key {
            tonic: 5,
            minor: false,
        };
        let am = Key {
            tonic: 9,
            minor: true,
        };
        let d = Key {
            tonic: 2,
            minor: false,
        };
        let em = Key {
            tonic: 4,
            minor: true,
        };
        assert!(c.compatible(g) && c.compatible(f) && c.compatible(am));
        assert!(!c.compatible(d), "two steps on the wheel");
        assert!(!c.compatible(em), "other letter, other number");
        let b = Key {
            tonic: 11,
            minor: false,
        };
        let e = Key {
            tonic: 4,
            minor: false,
        };
        assert!(b.compatible(e), "1B and 12B are neighbours");
    }

    #[test]
    fn detects_c_major_and_a_minor() {
        // I - IV - V - I in C major.
        let c = progression(
            &[&[60, 64, 67], &[65, 69, 72], &[67, 71, 74], &[60, 64, 67]],
            3,
        );
        assert_eq!(
            detect(&c, RATE),
            Some(Key {
                tonic: 0,
                minor: false
            })
        );
        // i - iv - V - i in A minor (harmonic: E major).
        let am = progression(
            &[&[57, 60, 64], &[62, 65, 69], &[64, 68, 71], &[57, 60, 64]],
            3,
        );
        assert_eq!(
            detect(&am, RATE),
            Some(Key {
                tonic: 9,
                minor: true
            })
        );
    }

    #[test]
    fn silence_and_short_audio_have_no_key() {
        assert_eq!(detect(&vec![0.0; 100_000], RATE), None);
        assert_eq!(detect(&[0.1; 100], RATE), None);
    }

    #[test]
    fn same_input_same_key() {
        let g = progression(&[&[67, 71, 74], &[72, 76, 79], &[74, 78, 81]], 2);
        let first = detect(&g, RATE);
        assert_eq!(first, detect(&g, RATE));
        assert_eq!(
            first,
            Some(Key {
                tonic: 7,
                minor: false
            })
        );
    }
}
