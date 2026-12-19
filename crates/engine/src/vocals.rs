//! Karaoke without the lead vocals (#100, first step): removes what sits
//! in the middle of the stereo picture, where most mixes put the lead
//! voice, and keeps the bass (also in the middle) through a 12 dB/octave low-pass.
//! Classic "centre cancellation": no model and no extra download; it works
//! best on studio mixes with a centred voice and leaves reverb tails and
//! stereo backing vocals. Machine-learning stem separation waits for an
//! owner decision (ADR-0012).
//!
//! Runs inside the audio callback: no allocation, a few multiplies per
//! frame.

/// Bass below this stays (Hz).
pub const BASS_CUTOFF_HZ: f32 = 160.0;
/// Switching on or off fades over this long, so it never clicks (s).
const RAMP_SECS: f32 = 0.08;

#[derive(Debug, Clone)]
pub struct VocalRemover {
    pub enabled: bool,
    /// Current amount 0 (original) … 1 (vocals removed).
    amount: f32,
    step: f32,
    alpha: f32,
    /// Two one-pole low-pass stages (12 dB per octave).
    low: [f32; 2],
}

impl VocalRemover {
    pub fn new(rate: u32) -> Self {
        let rate = rate.max(1) as f32;
        let rc = 1.0 / (2.0 * std::f32::consts::PI * BASS_CUTOFF_HZ);
        let dt = 1.0 / rate;
        Self {
            enabled: false,
            amount: 0.0,
            step: 1.0 / (RAMP_SECS * rate),
            alpha: dt / (rc + dt),
            low: [0.0; 2],
        }
    }

    /// Processes interleaved stereo frames in place.
    pub fn process(&mut self, out: &mut [f32]) {
        if !self.enabled && self.amount == 0.0 {
            return;
        }
        let target = if self.enabled { 1.0 } else { 0.0 };
        for frame in out.as_chunks_mut::<2>().0 {
            let (l, r) = (frame[0], frame[1]);
            let mid = 0.5 * (l + r);
            let side = 0.5 * (l - r);
            self.low[0] += self.alpha * (mid - self.low[0]);
            self.low[1] += self.alpha * (self.low[0] - self.low[1]);
            let low = self.low[1];
            if self.amount != target {
                self.amount = if target > self.amount {
                    (self.amount + self.step).min(1.0)
                } else {
                    (self.amount - self.step).max(0.0)
                };
            }
            let a = self.amount;
            frame[0] = (1.0 - a) * l + a * (low + side);
            frame[1] = (1.0 - a) * r + a * (low - side);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, rate: u32, frames: usize, left: f32, right: f32) -> Vec<f32> {
        (0..frames)
            .flat_map(|i| {
                let s = (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin();
                [s * left, s * right]
            })
            .collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn off_changes_nothing() {
        let mut v = VocalRemover::new(48_000);
        let mut x = sine(440.0, 48_000, 4800, 1.0, 1.0);
        let orig = x.clone();
        v.process(&mut x);
        assert_eq!(x, orig);
    }

    #[test]
    fn removes_a_centred_voice_and_keeps_side_and_bass() {
        let rate = 48_000;
        let mut v = VocalRemover::new(rate);
        v.enabled = true;
        // Centred "voice" at 1 kHz: gone after the ramp.
        let mut voice = sine(1000.0, rate, 48_000, 1.0, 1.0);
        v.process(&mut voice);
        assert!(
            rms(&voice[24_000..]) < 0.05,
            "voice left: {}",
            rms(&voice[24_000..])
        );

        // A guitar only on the left stays (at half level on both sides).
        let mut v = VocalRemover::new(rate);
        v.enabled = true;
        let mut guitar = sine(1000.0, rate, 48_000, 1.0, 0.0);
        v.process(&mut guitar);
        assert!(rms(&guitar[24_000..]) > 0.3);

        // Centred bass at 60 Hz mostly stays.
        let mut v = VocalRemover::new(rate);
        v.enabled = true;
        let mut bass = sine(60.0, rate, 48_000, 1.0, 1.0);
        v.process(&mut bass);
        assert!(
            rms(&bass[24_000..]) > 0.55,
            "bass: {}",
            rms(&bass[24_000..])
        );
    }

    #[test]
    fn switches_without_a_jump() {
        let rate = 48_000;
        let mut v = VocalRemover::new(rate);
        v.enabled = true;
        let mut x = sine(1000.0, rate, 960, 1.0, 1.0);
        v.process(&mut x);
        // The first frames are still nearly the original.
        let orig = sine(1000.0, rate, 960, 1.0, 1.0);
        assert!((x[2] - orig[2]).abs() < 0.01);
        let max_step = x
            .windows(2)
            .step_by(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(max_step < 0.5);
    }
}
