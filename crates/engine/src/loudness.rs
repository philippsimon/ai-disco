//! Loudness measurement (EBU R128 / ITU-R BS.1770 integrated loudness) and a
//! master peak limiter. The measurement is deterministic so it can be cached
//! with the track analysis; the limiter is allocation-free and runs in the
//! audio callback.

use crate::decode::Pcm;

/// Default level every song is brought to, in LUFS (streaming services use
/// about -14; a party mix sits a bit louder).
pub const DEFAULT_TARGET_LUFS: f64 = -14.0;
/// Most a song is turned down or up by normalisation, in dB.
pub const MAX_CUT_DB: f64 = 12.0;
pub const MAX_BOOST_DB: f64 = 9.0;

/// Second-order IIR filter (direct form I).
#[derive(Debug, Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 3],
    x: [f64; 2],
    y: [f64; 2],
}

impl Biquad {
    fn new(b: [f64; 3], a: [f64; 3]) -> Self {
        Self {
            b,
            a,
            x: [0.0; 2],
            y: [0.0; 2],
        }
    }

    fn process(&mut self, v: f64) -> f64 {
        let out = self.b[0] * v + self.b[1] * self.x[0] + self.b[2] * self.x[1]
            - self.a[1] * self.y[0]
            - self.a[2] * self.y[1];
        self.x = [v, self.x[0]];
        self.y = [out, self.y[0]];
        out
    }
}

/// The two K-weighting stages (high shelf, then high pass) for `rate`,
/// derived for any sample rate as in BS.1770.
fn k_weighting(rate: f64) -> (Biquad, Biquad) {
    let pi = std::f64::consts::PI;
    let f0 = 1_681.974_450_955_533;
    let g = 3.999_843_853_973_347;
    let q = 0.707_175_236_955_419_6;
    let k = (pi * f0 / rate).tan();
    let vh = 10f64.powf(g / 20.0);
    let vb = vh.powf(0.499_666_774_154_541_6);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Biquad::new(
        [
            (vh + vb * k / q + k * k) / a0,
            2.0 * (k * k - vh) / a0,
            (vh - vb * k / q + k * k) / a0,
        ],
        [1.0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
    );
    let f0 = 38.135_470_876_024_44;
    let q = 0.500_327_037_323_877_3;
    let k = (pi * f0 / rate).tan();
    let a0 = 1.0 + k / q + k * k;
    let high_pass = Biquad::new(
        [1.0, -2.0, 1.0],
        [1.0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
    );
    (shelf, high_pass)
}

/// Integrated loudness of stereo PCM in LUFS, or None for silence and
/// material shorter than one 400 ms block.
pub fn integrated_lufs(pcm: &Pcm) -> Option<f64> {
    let rate = pcm.rate as f64;
    let (s, h) = k_weighting(rate);
    let mut filters = [(s, h), (s, h)];
    // Mean square per 100 ms step; blocks are 4 steps (400 ms, 75 % overlap).
    let step = (rate / 10.0).round() as usize;
    if step == 0 {
        return None;
    }
    let mut steps: Vec<f64> = Vec::new();
    let mut acc = 0.0;
    let mut n = 0;
    for frame in pcm.samples.as_chunks::<2>().0 {
        for (c, v) in frame.iter().enumerate() {
            let (shelf, hp) = &mut filters[c];
            let w = hp.process(shelf.process(*v as f64));
            acc += w * w;
        }
        n += 1;
        if n == step {
            steps.push(acc / step as f64);
            acc = 0.0;
            n = 0;
        }
    }
    let blocks: Vec<f64> = steps
        .windows(4)
        .map(|w| w.iter().sum::<f64>() / 4.0)
        .collect();
    let lufs = |ms: f64| -0.691 + 10.0 * ms.log10();
    let gated = |threshold: f64| -> Option<f64> {
        let kept: Vec<f64> = blocks
            .iter()
            .copied()
            .filter(|ms| *ms > 0.0 && lufs(*ms) > threshold)
            .collect();
        (!kept.is_empty()).then(|| kept.iter().sum::<f64>() / kept.len() as f64)
    };
    // Absolute gate at -70 LUFS, then a relative gate 10 LU below.
    let abs = gated(-70.0)?;
    let rel = gated(lufs(abs) - 10.0)?;
    Some((lufs(rel) * 100.0).round() / 100.0)
}

/// Gain (linear) that brings a song measured at `lufs` to `target`.
pub fn normalisation_gain(lufs: f64, target: f64) -> f32 {
    let db = (target - lufs).clamp(-MAX_CUT_DB, MAX_BOOST_DB);
    db_to_gain(db)
}

pub fn db_to_gain(db: f64) -> f32 {
    10f64.powf(db / 20.0) as f32
}

/// Peak limiter on the master: instant attack, smooth release, so the
/// output never exceeds the ceiling and does not clip.
#[derive(Debug, Clone, Copy)]
pub struct Limiter {
    /// Ceiling as linear amplitude (e.g. -1 dBFS = 0.891).
    pub ceiling: f32,
    gain: f32,
    release: f32,
    /// Lowest gain applied since the last call to `take_reduction`.
    min_gain: f32,
}

impl Limiter {
    pub fn new(rate: u32, ceiling_db: f64) -> Self {
        Self {
            ceiling: db_to_gain(ceiling_db),
            gain: 1.0,
            // Recover about 63 % of the reduction within 150 ms.
            release: 1.0 - (-1.0 / (0.15 * rate.max(1) as f32)).exp(),
            min_gain: 1.0,
        }
    }

    /// Limits interleaved stereo samples in place.
    pub fn process(&mut self, buf: &mut [f32]) {
        for frame in buf.as_chunks_mut::<2>().0 {
            let peak = frame[0].abs().max(frame[1].abs());
            // Highest gain that keeps this frame under the ceiling.
            let needed = if peak > self.ceiling {
                self.ceiling / peak
            } else {
                1.0
            };
            if needed < self.gain {
                self.gain = needed;
            } else {
                self.gain += (needed - self.gain) * self.release;
            }
            self.min_gain = self.min_gain.min(self.gain);
            frame[0] *= self.gain;
            frame[1] *= self.gain;
        }
    }

    /// Strongest gain reduction in dB since the last call (0 = none).
    pub fn take_reduction_db(&mut self) -> f32 {
        let g = std::mem::replace(&mut self.min_gain, self.gain);
        -20.0 * g.max(1e-6).log10()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(amp: f32, freq: f32, secs: f32, rate: u32) -> Pcm {
        let frames = (secs * rate as f32) as usize;
        let mut samples = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let v = amp * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin();
            samples.push(v);
            samples.push(v);
        }
        Pcm { rate, samples }
    }

    #[test]
    fn full_scale_sine_is_about_zero_lufs() {
        // BS.1770: a 0 dBFS 1 kHz sine on both channels reads 0 LUFS
        // (-3.01 per channel).
        for rate in [44_100, 48_000] {
            let l = integrated_lufs(&sine(1.0, 1000.0, 5.0, rate)).unwrap();
            assert!(l.abs() < 0.15, "{rate}: {l}");
        }
    }

    #[test]
    fn half_amplitude_is_six_db_quieter() {
        let a = integrated_lufs(&sine(1.0, 1000.0, 5.0, 48_000)).unwrap();
        let b = integrated_lufs(&sine(0.5, 1000.0, 5.0, 48_000)).unwrap();
        assert!((a - b - 6.02).abs() < 0.1, "{a} vs {b}");
    }

    #[test]
    fn silence_has_no_loudness() {
        assert_eq!(integrated_lufs(&sine(0.0, 1000.0, 2.0, 48_000)), None);
        assert_eq!(integrated_lufs(&sine(0.5, 1000.0, 0.2, 48_000)), None);
    }

    #[test]
    fn silent_parts_do_not_lower_the_reading() {
        let loud = sine(0.5, 1000.0, 5.0, 48_000);
        let mut with_gap = loud.clone();
        with_gap.samples.extend(vec![0.0; 48_000 * 2 * 5]);
        let a = integrated_lufs(&loud).unwrap();
        let b = integrated_lufs(&with_gap).unwrap();
        assert!((a - b).abs() < 0.2, "{a} vs {b}");
    }

    #[test]
    fn gain_is_clamped() {
        assert!((normalisation_gain(-20.0, -14.0) - db_to_gain(6.0)).abs() < 1e-6);
        assert!((normalisation_gain(-40.0, -14.0) - db_to_gain(MAX_BOOST_DB)).abs() < 1e-6);
        assert!((normalisation_gain(0.0, -14.0) - db_to_gain(-MAX_CUT_DB)).abs() < 1e-6);
    }

    #[test]
    fn limiter_keeps_peaks_below_ceiling() {
        let mut l = Limiter::new(48_000, -1.0);
        let mut buf: Vec<f32> = sine(1.5, 200.0, 1.0, 48_000).samples;
        l.process(&mut buf);
        let ceiling = db_to_gain(-1.0);
        assert!(buf.iter().all(|s| s.abs() <= ceiling + 1e-6));
        assert!(l.take_reduction_db() > 3.0);
    }

    #[test]
    fn limiter_leaves_quiet_audio_alone() {
        let mut l = Limiter::new(48_000, -1.0);
        let orig: Vec<f32> = sine(0.5, 200.0, 0.5, 48_000).samples;
        let mut buf = orig.clone();
        l.process(&mut buf);
        assert_eq!(buf, orig);
        assert_eq!(l.take_reduction_db(), 0.0);
    }
}
